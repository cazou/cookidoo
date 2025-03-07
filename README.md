# Cookidoo

A smart kitchen scale, without AI.

## General project
Here are the main components:
 - ESP32 (TBC)
 - Display: Color LED 320x240 pixels, SPI interface with ILI9341 protocol
 - Containers identification: NFC Reader PN532. Only SPI interface. I2C will not work with ESP32 because of unsupported clock stretching
 - Power: 3.7V battery with USB-C connector.
   - USB-C will also be used for serial acess to the ESP32 (debug + flashing)
   - 4056 chip is used for charging the battery and providing uninterrupted power to the whole board.
   - a DC-DC step-up converter is also necessary to bring the 4056 unstable output to 5V stable.
 - WiFi will be used to configure the recipes: Get a battery that can support that
 - Maybe an RTC module will also be used, should have its own battery

## PIN usage

|------------------|--------|-----------|-----------------------|--------------------------------|
| Device           | Driver | Interface | PINs                  | Comments                       |
|------------------|--------|-----------|-----------------------|--------------------------------|
| LCD              | SPI    | SPI       | 22, 23, 18, 19, 21    | All outputs                    |
| NFC              | pn532  | HSU       | 33, 34                | TX: 33, RX: 34                 |
| Load sensor      | hx711  | serial    | 32, 35                | SCK: 32 , DT: 35               |
| 6 buttons        | GPIO   | GPIO      | 4, 13, 14, 16, 17, 25 | 4 is used as power on button   |
| Battery level    | ADC    | ADC       | 36                    | Input only                     |
| Battery charging | GPIO   | GPIO      | 39                    | Input only                     |
| USB-C Debug      | N/A    | JTAG      | 0, 1, 2, 3, 12, 15    | 0, 2, 12, 15 usable. UART: 1,3 |
|------------------|--------|-----------|-----------------------|--------------------------------|

TODO: Each device (LCD/NFC/Load sensor) should have an extra pin to drive power

## SPI

brown: reset -> 23
blue: dc -> 22
yellow: cs -> 21
orange: clk -> 18
green: data in -> 19
white: gnd -> gnd
purple: vcc -> 3v3

The LCD screen will be interfaced with SPI

There should be a nice connector for the SPI interface:
 - [Flat cable](https://www.digikey.ca/en/products/detail/molex/0151670264/3281517)
 - [Flat connector](https://www.digikey.ca/en/products/detail/gct/FFC3B07-10-T/10656953)

## Buttons

Would be nice to have 6 buttons (Up, down, left, right, OK, Cancel) -> 6 GPIOs are needed.
BTN0 -> 001
BTN1 -> 010
BTN2 -> 011
BTN3 -> 100
BTN4 -> 101
BTN5 -> 110

A good idea would be to simulate the behavior. Another good solution would be a touchscreen

## TODO
 - Schematics
 - 3D designs
 - Test NFC on metal dishes
 - re-test NFC on SPI

## Components
Load sensor: https://www.mouser.ca/ProductDetail/485-4541
Regulator: https://www.mouser.ca/ProductDetail/584-LT1303CN8-5%23PBF
Capas: ?
Resistors: ?
Diodes: ?
