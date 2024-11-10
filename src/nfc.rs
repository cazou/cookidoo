use core::convert::Infallible;
use core::task::Poll;
use core::time::Duration;
use embedded_io::{Read, ReadReady, Write};
use esp_hal::uart::{Config, ConfigError, Error, Uart};
use esp_hal::{
    gpio::{
        interconnect::{PeripheralInput, PeripheralOutput},
        InputPin,
    },
    peripheral::Peripheral,
    peripherals::UART1,
};
use esp_println::println;
use pn532::{
    requests::{Command, MifareCommand},
    CountDown, Interface, Request,
};

const WAKEUP_BYTES: [u8; 16] = [
    0x55, 0x55, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

pub struct SerialPortInterface<'a> {
    port: Uart<'a, Blocking>,
}

impl<'a> SerialPortInterface<'a> {
    // FIXME: Should be able to set any UART (0, 1, 2, 3)
    pub fn new(
        uart: UART1,
        rx: impl Peripheral<P = impl PeripheralInput> + 'a,
        tx: impl Peripheral<P = impl PeripheralOutput> + 'a,
    ) -> Result<SerialPortInterface<'a>, ConfigError> {
        let port = Uart::new(uart, Config::default().with_baudrate(115200))?;
        let mut port = port.with_rx(rx).with_tx(tx);

        port.write_all(&WAKEUP_BYTES).unwrap();

        Ok(SerialPortInterface { port })
    }
}

impl<'a> Interface for SerialPortInterface<'a> {
    type Error = Error;

    fn write(&mut self, frame: &mut [u8]) -> Result<(), Self::Error> {
        //println!("Writing: {frame:?}");
        self.port.write_all(frame)?;
        Ok(())
    }

    fn wait_ready(&mut self) -> Poll<Result<(), Self::Error>> {
        let ret = self.port.read_ready();
        if ret? {
            Poll::Ready(Ok(()))
        } else {
            Poll::Pending
        }
    }

    fn read(&mut self, buf: &mut [u8]) -> Result<(), Self::Error> {
        self.port.read_bytes(buf)?;
        //println!("Read: {buf:?}");
        Ok(())
    }
}

pub struct MifareRequest;

impl MifareRequest {
    pub fn auth_page(page: u8, uid: &[u8; 4], key: &[u8; 6]) -> Request<13> {
        let mut data = [0u8; 13];
        data[0] = 1;
        data[1] = MifareCommand::AuthenticationWithKeyB as u8;
        data[2] = page;
        data[3..9].copy_from_slice(key);
        data[9..13].copy_from_slice(uid);
        Request::new(Command::InDataExchange, data)
    }
}

use esp_hal::{time, Blocking};

pub struct SysTimer {
    start: time::Instant,
    duration: Duration,
}

impl SysTimer {
    pub fn new() -> SysTimer {
        SysTimer {
            start: time::now(),
            duration: Duration::from_millis(0),
        }
    }
}

impl Default for SysTimer {
    fn default() -> SysTimer {
        SysTimer::new()
    }
}

impl CountDown for SysTimer {
    type Time = Duration;

    fn start<T>(&mut self, count: T)
    where
        T: Into<Self::Time>,
    {
        self.start = time::now();
        self.duration = count.into();
    }

    fn wait(&mut self) -> nb::Result<(), Infallible> {
        if (time::now() - self.start).to_millis() as u128 >= self.duration.as_millis() {
            Ok(())
        } else {
            Err(nb::Error::WouldBlock)
        }
    }
}
