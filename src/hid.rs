use esp_hal::gpio::{Event, Input, Io, Level};

use core::cell::RefCell;
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, mutex::Mutex};

use crate::{cookidoo::{Cookidoo, CookidooEvent}};

extern crate alloc;

const BUTTON_COUNT: usize = 7;
static BUTTONS: Mutex<CriticalSectionRawMutex, RefCell<[Option<PushButton>; BUTTON_COUNT]>> =
    Mutex::new(RefCell::new([None, None, None, None, None, None, None]));

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum ButtonId {
    TopLeft,
    MiddleLeft,
    BottomLeft,
    TopRight,
    MiddleRight,
    BottomRight,
    Center,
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
            Event::RisingEdge => Cookidoo::signal(CookidooEvent::ButtonPressed(button.id)).await,
            Event::FallingEdge => Cookidoo::signal(CookidooEvent::ButtonReleased(button.id)).await,
            _ => continue,
        }
    }
}

pub struct HID;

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
