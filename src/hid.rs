use esp_hal::{
    gpio::{Event, Input, Io, Level},
    handler,
    interrupt::{InterruptConfigurable, Priority},
};

use core::cell::RefCell;
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel, mutex::Mutex};
use esp_println::println;

extern crate alloc;
use alloc::sync::Arc;

const BUTTON_COUNT: usize = 7;
// TODO: Move buttons array in the HID_INSTANCE
static BUTTONS: Mutex<CriticalSectionRawMutex, RefCell<[Option<PushButton>; BUTTON_COUNT]>> =
    Mutex::new(RefCell::new([None, None, None, None, None, None, None]));

static HID_INSTANCE: Mutex<CriticalSectionRawMutex, HID> = Mutex::new(HID {
    mappings: [
        (ButtonId::TopLeft, None),
        (ButtonId::MiddleLeft, None),
        (ButtonId::BottomLeft, None),
        (ButtonId::TopRight, None),
        (ButtonId::MiddleRight, None),
        (ButtonId::BottomRight, None),
        (ButtonId::Center, None),
    ],
});

//TODO: Move channel in the HID_INSTANCE
static CHANNEL: Channel<CriticalSectionRawMutex, HIDEvent, 16> = Channel::new();

pub enum HIDEvent {
    ButtonPressed(ButtonId),
    ButtonReleased(ButtonId),
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ButtonId {
    TopLeft,
    MiddleLeft,
    BottomLeft,
    TopRight,
    MiddleRight,
    BottomRight,
    Center,
}

pub trait Interactable {
    fn pressed(&self, id: ButtonId);
    fn released(&self, id: ButtonId);
}

// FIXME: Check if we could get rid of the interrupt and just add an embassy task per button that
// calls pin.wait_for_any_edge()
#[handler(priority=Priority::Priority1)]
fn handler() {
    let mut buttons = BUTTONS.try_lock().unwrap();
    // TODO: Log error if this fails

    for b in buttons.get_mut().iter_mut() {
        if b.is_none() {
            continue;
        }

        let b = b.as_mut().unwrap();

        match b.update_state() {
            Event::RisingEdge => {
                b.pin.clear_interrupt();
                let _ = CHANNEL.try_send(HIDEvent::ButtonPressed(b.id));
                // TODO: Log error if this fails
            }
            Event::FallingEdge => {
                b.pin.clear_interrupt();
                let _ = CHANNEL.try_send(HIDEvent::ButtonReleased(b.id));
                // TODO: Log error if this fails
            }
            _ => {
                println!("Unmanaged event (Debounce missing ?)");
            }
        }
    }
}

pub struct HID {
    // Maps button id to a dyn Interactable trait
    mappings: [(ButtonId, Option<Arc<dyn Interactable + Send + Sync>>); BUTTON_COUNT],
}

#[embassy_executor::task]
async fn hid_task() {
    loop {
        match CHANNEL.receive().await {
            HIDEvent::ButtonPressed(id) => HID_INSTANCE.lock().await.pressed(id),
            HIDEvent::ButtonReleased(id) => HID_INSTANCE.lock().await.released(id),
        }
    }
}

impl HID {
    pub async fn start(spawner: &Spawner, io: &mut Io) {
        // Set the interrupt handler for GPIO interrupts.
        io.set_interrupt_handler(handler);

        spawner.spawn(hid_task()).unwrap();
    }

    pub async fn map_button(id: ButtonId, hw: Input<'static>) -> Result<(), usize> {
        let mut buttons = BUTTONS.lock().await;

        for b in buttons.get_mut().iter_mut() {
            if !b.is_none() {
                if b.as_ref().unwrap().id == id {
                    // TODO: Manage errors, this is a "already mapped" error
                    return Err(2);
                }

                continue;
            }

            b.replace(PushButton::new(hw, id));
            break;
        }

        Ok(())
    }

    pub async fn add_interaction(id: ButtonId, action: Arc<dyn Interactable + Send + Sync>) {
        let mut hid = HID_INSTANCE.lock().await;
        for mapping in hid.mappings.iter_mut() {
            if mapping.0 == id {
                mapping.1.replace(action.clone());
                break;
            }
        }
    }

    pub fn pressed(&self, id: ButtonId) {
        println!("Button {id:?} pressed");
        match &self.mappings[id as usize].1 {
            None => println!("No mapping for button {id:?}"),
            Some(action) => action.pressed(id),
        }
    }

    pub fn released(&self, id: ButtonId) {
        println!("Button {id:?} released");
        match &self.mappings[id as usize].1 {
            None => println!("No mapping for button {id:?}"),
            Some(action) => action.released(id),
        }
    }
}

struct PushButton<'a> {
    pub state: Level,
    pub pin: Input<'a>,
    pub id: ButtonId,
}

impl<'a> PushButton<'a> {
    pub fn new(mut pin: Input<'a>, id: ButtonId) -> PushButton<'a> {
        pin.listen(Event::AnyEdge);
        PushButton {
            state: pin.level(),
            pin,
            id,
        }
    }

    pub fn update_state(&mut self) -> Event {
        let old_state = self.state;
        self.state = self.pin.level();

        match (self.pin.level(), old_state) {
            (Level::Low, Level::Low) => Event::LowLevel,
            (Level::High, Level::High) => Event::HighLevel,
            (Level::Low, Level::High) => Event::FallingEdge,
            (Level::High, Level::Low) => Event::RisingEdge,
        }
    }
}
