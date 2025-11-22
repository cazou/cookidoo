use alloc::sync::Arc;
use embassy_time::{Duration, Timer};
use esp_hal::gpio::{Event, Input, Io, Level};

use core::cell::RefCell;
use embassy_executor::Spawner;
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex, mutex::Mutex, rwlock::RwLock, signal::Signal,
};

use crate::cookidoo::{Cookidoo, CookidooEvent};

extern crate alloc;

const BUTTON_COUNT: usize = 7;
static BUTTONS: Mutex<
    CriticalSectionRawMutex,
    RefCell<[Option<Arc<RwLock<CriticalSectionRawMutex, PushButton>>>; BUTTON_COUNT]>,
> = Mutex::new(RefCell::new([None, None, None, None, None, None, None]));
static LONG_PRESS_SIGNAL: Signal<
    CriticalSectionRawMutex,
    Arc<RwLock<CriticalSectionRawMutex, PushButton>>,
> = Signal::new();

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
async fn hid_button_task0(button: Arc<RwLock<CriticalSectionRawMutex, PushButton<'static>>>) {
    hid_button_task_work(button.clone()).await
}

#[embassy_executor::task]
async fn hid_button_task1(button: Arc<RwLock<CriticalSectionRawMutex, PushButton<'static>>>) {
    hid_button_task_work(button.clone()).await
}

#[embassy_executor::task]
async fn hid_button_task2(button: Arc<RwLock<CriticalSectionRawMutex, PushButton<'static>>>) {
    hid_button_task_work(button.clone()).await
}

#[embassy_executor::task]
async fn hid_button_task3(button: Arc<RwLock<CriticalSectionRawMutex, PushButton<'static>>>) {
    hid_button_task_work(button.clone()).await
}

#[embassy_executor::task]
async fn hid_button_task4(button: Arc<RwLock<CriticalSectionRawMutex, PushButton<'static>>>) {
    hid_button_task_work(button.clone()).await
}

#[embassy_executor::task]
async fn hid_button_task5(button: Arc<RwLock<CriticalSectionRawMutex, PushButton<'static>>>) {
    hid_button_task_work(button.clone()).await
}

#[embassy_executor::task]
async fn hid_button_task6(button: Arc<RwLock<CriticalSectionRawMutex, PushButton<'static>>>) {
    hid_button_task_work(button.clone()).await
}

#[embassy_executor::task]
async fn long_press_detector() {
    loop {
        let button = LONG_PRESS_SIGNAL.wait().await;

        Timer::after(Duration::from_millis(700)).await;

        if button.read().await.state == Level::High {
            Cookidoo::signal(CookidooEvent::ButtonLongPressed(button.read().await.id)).await;
        }
    }
}

async fn hid_button_task_work(button: Arc<RwLock<CriticalSectionRawMutex, PushButton<'static>>>) {
    let id = button.read().await.id;
    loop {
        button.read().await.wait_event().await;
        let event = button.write().await.next_event().await;
        match event {
            Event::RisingEdge => {
                LONG_PRESS_SIGNAL.signal(button.clone());
                Cookidoo::signal(CookidooEvent::ButtonPressed(id)).await;
            }
            Event::FallingEdge => Cookidoo::signal(CookidooEvent::ButtonReleased(id)).await,
            _ => continue,
        }
    }
}

pub struct HID;

impl HID {
    pub async fn start(spawner: &Spawner, _io: &mut Io) {
        let buttons = BUTTONS.lock().await;
        for (id, button) in buttons.borrow().iter().enumerate() {
            let button = button.as_ref();
            if let Some(b) = button {
                match id {
                    0 => spawner.spawn(hid_button_task0(b.clone())).unwrap(),
                    1 => spawner.spawn(hid_button_task1(b.clone())).unwrap(),
                    2 => spawner.spawn(hid_button_task2(b.clone())).unwrap(),
                    3 => spawner.spawn(hid_button_task3(b.clone())).unwrap(),
                    4 => spawner.spawn(hid_button_task4(b.clone())).unwrap(),
                    5 => spawner.spawn(hid_button_task5(b.clone())).unwrap(),
                    6 => spawner.spawn(hid_button_task6(b.clone())).unwrap(),
                    _ => {}
                }
            }
        }

        spawner.spawn(long_press_detector()).unwrap();
    }

    pub async fn map_button(id: ButtonId, hw: Input<'static>) -> Result<(), usize> {
        let mut buttons = BUTTONS.lock().await;

        for button in buttons.get_mut().iter_mut() {
            if let Some(b) = button {
                if b.read().await.id == id {
                    // TODO: Manage errors, this is a "already mapped" error
                    return Err(2);
                }
            } else {
                button.replace(Arc::new(RwLock::new(PushButton::new(hw, id))));
                break;
            }
        }

        Ok(())
    }
}

#[derive(Debug)]
struct PushButton<'a> {
    pub state: Level,
    pub pin: Arc<Mutex<CriticalSectionRawMutex, Input<'a>>>,
    pub id: ButtonId,
}

impl<'a> PushButton<'a> {
    pub fn new(mut pin: Input<'a>, id: ButtonId) -> PushButton<'a> {
        pin.listen(Event::AnyEdge);
        PushButton {
            state: pin.level(),
            pin: Arc::new(Mutex::new(pin)),
            id,
        }
    }

    pub async fn update_state(&mut self) -> Event {
        let pin = self.pin.lock().await;
        let old_state = self.state;
        self.state = pin.level();

        match (self.state, old_state) {
            (Level::Low, Level::Low) => Event::LowLevel,
            (Level::High, Level::High) => Event::HighLevel,
            (Level::Low, Level::High) => Event::FallingEdge,
            (Level::High, Level::Low) => Event::RisingEdge,
        }
    }

    pub async fn wait_event(&self) {
        self.pin.lock().await.wait_for_any_edge().await;
    }

    pub async fn next_event(&mut self) -> Event {
        self.update_state().await
    }
}
