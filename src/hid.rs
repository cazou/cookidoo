use esp_hal::gpio::{Event, Input, Io, Level};

use core::cell::RefCell;
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, mutex::Mutex};
use esp_println::println;

extern crate alloc;
use alloc::sync::Arc;

const BUTTON_COUNT: usize = 7;
// TODO: Move buttons array in the HID_INSTANCE
static BUTTONS: Mutex<CriticalSectionRawMutex, RefCell<[Option<PushButton>; BUTTON_COUNT]>> =
    Mutex::new(RefCell::new([None, None, None, None, None, None, None]));

// FIXME: There should be no mappings here, the main event loop should just manage events that have
// a ButtonId argument. Here, it will only be sent to the event loop.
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

#[embassy_executor::task]
async fn hid_button_task1(button: PushButton<'static>) {
    hid_button_task_work(button).await
}

#[embassy_executor::task]
async fn hid_button_task2(button: PushButton<'static>) {
    hid_button_task_work(button).await
}

#[embassy_executor::task]
async fn hid_button_task3(button: PushButton<'static>) {
    hid_button_task_work(button).await
}

#[embassy_executor::task]
async fn hid_button_task4(button: PushButton<'static>) {
    hid_button_task_work(button).await
}

#[embassy_executor::task]
async fn hid_button_task5(button: PushButton<'static>) {
    hid_button_task_work(button).await
}

#[embassy_executor::task]
async fn hid_button_task6(button: PushButton<'static>) {
    hid_button_task_work(button).await
}

#[embassy_executor::task]
async fn hid_button_task7(button: PushButton<'static>) {
    hid_button_task_work(button).await
}

async fn hid_button_task_work(mut button: PushButton<'static>) {
    loop {
        match button.next_event().await {
            Event::RisingEdge => HID_INSTANCE.lock().await.pressed(button.id),
            Event::FallingEdge => HID_INSTANCE.lock().await.released(button.id),
            _ => continue,
        }
    }
}

pub struct HID {
    // Maps button id to a dyn Interactable trait
    mappings: [(ButtonId, Option<Arc<dyn Interactable + Send + Sync>>); BUTTON_COUNT],
}

impl HID {
    pub async fn start(spawner: &Spawner, _io: &mut Io) {
        let buttons = BUTTONS.lock().await;
        for (id, button) in buttons.borrow_mut().iter_mut().enumerate() {
            let button = button.take();
            if let Some(b) = button {
                match id {
                    0 => spawner.spawn(hid_button_task1(b)).unwrap(),
                    1 => spawner.spawn(hid_button_task2(b)).unwrap(),
                    2 => spawner.spawn(hid_button_task3(b)).unwrap(),
                    3 => spawner.spawn(hid_button_task4(b)).unwrap(),
                    4 => spawner.spawn(hid_button_task5(b)).unwrap(),
                    5 => spawner.spawn(hid_button_task6(b)).unwrap(),
                    6 => spawner.spawn(hid_button_task7(b)).unwrap(),
                    _ => {}
                }
            }
        }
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

    pub async fn next_event(&mut self) -> Event {
        self.pin.wait_for_any_edge().await;

        self.update_state()
    }
}
