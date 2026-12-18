# PhantomHID Microcontroller Firmware (ESP32-S3 / Raspberry Pi Pico)

This firmware turns an **ESP32-S3** or **Raspberry Pi Pico** into an out-of-band USB Keyboard + Mouse bridge controlled over UART/Serial (`115200` baud) by `hardware-bridge`.

## Wiring
- **ESP32-S3 DevKit (Dual-USB):**
  - **USB-OTG port** -> Plug into the **Target PC / HMI** (enumerates as USB Keyboard + Mouse).
  - **UART/COM port** -> Plug into the **PhantomHID Host PC** (`hardware-bridge` auto-detects the COM port).
- **Raspberry Pi Pico:**
  - **Micro-USB port** -> Plug into the **Target PC / HMI**.
  - **UART0 (`GP0` TX / `GP1` RX / `GND`)** -> Connect via a USB-to-TTL adapter to the **PhantomHID Host PC**.

## Flashing
Using PlatformIO:
```bash
pio run -e esp32s3 -t upload
# or for Raspberry Pi Pico:
pio run -e pico -t upload
```
