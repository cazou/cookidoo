use esp_hal::{
    analog::adc::{Adc, AdcChannel, AdcPin, RegisterAccess}, gpio::GpioPin, time::now
};
use esp_println::println;

pub struct Battery<'a, ADC, const GPIONUM: u8> {
    adc: Adc<'a, ADC>,
    pin: AdcPin<GpioPin<GPIONUM>, ADC>,
    low_level: u8,
    critical_level: u8,
}

#[derive(PartialEq, Eq)]
pub enum BatteryState {
    Normal,
    Low,
    Critical,
    Charging,
    Unknown,
}

impl<'a, ADC, const GPIONUM: u8> Battery<'a, ADC, GPIONUM>
where
    ADC: RegisterAccess,
    GpioPin<GPIONUM>: AdcChannel
{
    pub fn new(adc: Adc<'a, ADC>, pin: AdcPin<GpioPin<GPIONUM>, ADC>) -> Battery<'a, ADC, GPIONUM> {
        Battery {
            adc,
            pin,
            low_level: 20,
            critical_level: 10,
        }
    }

    pub fn current_level(&mut self) -> u8 {
        // Attenuation: 2.5 -> 100 mV ~ 1250 mV
        // R1: 22000
        // R2: 10000
        // 4.2V -> 1.313V -> 4096
        // (4V -> 1250 -> -> 4096)
        // 3.3V -> 1.031V -> 3378
        // For discharge
        // Let's use 3 zones:
        //  - 0V - 3.3V -> 0%
        //  - 3.3V - 4V -> Linear
        //  - 4V - 4.2V -> 100%
        // For charge ???
        //let max_voltage = 1333; // Should be 1250 with 2.5 attenuation, but ho well...
        // 0 -> 150
        // 4096 -> 3200
        let min_voltage = 150; //2450;
        let max_voltage = 3200; //2450;
        let raw: usize = self.current_level_raw();
        let raw_voltage = 150 + (max_voltage - min_voltage) * raw/4096;
        // vout = vin*(r2/(r1+r2))
        // vin = vout * (r1+r2)/r2
        let r1 = 22000;
        let r2 = 10000;
        let voltage = raw_voltage * (r1+r2) / r2;

        println!("{} raw: {raw} voltage_pin:{raw_voltage}mV voltage_bat: {voltage}mV", now());

        if voltage >= 4000 {
            return 100;
        }
        if voltage < 3300 {
            return 0;
        }

        ((100 * (voltage - 3300)) / 700) as u8

        //((100*(raw - 3378)) / (4096 - 3378)) as u8
    }

    pub fn current_level_raw(&mut self) -> usize {
        let mut raw = [0u16; 16];
        for i in 0..raw.len() {
            raw[i] = nb::block!(self.adc.read_oneshot(&mut self.pin)).unwrap();
        }

        // FIXME: esp-hal (0.23.1) currently disables the invertion, and it is not configurable.
        4096 - (raw.iter().fold(0, |v, a| v + *a) as usize / raw.len())
    }

    pub fn is_charging(&self) -> bool {
        false
    }

    pub fn state(&mut self) -> BatteryState {
        let current_level = self.current_level();
        if self.is_charging() {
            BatteryState::Charging
        } else if current_level <= self.critical_level {
            BatteryState::Critical
        } else if current_level <= self.low_level {
            BatteryState::Low
        } else {
            BatteryState::Normal
        }
    }
}
