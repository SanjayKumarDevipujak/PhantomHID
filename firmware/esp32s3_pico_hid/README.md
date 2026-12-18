# PhantomHID Microcontroller Firmware (ESP32-S3 / Raspberry Pi Pico)

You do **not** need a pre-configured board—flash any off-the-shelf **ESP32-S3** or **Raspberry Pi Pico** in ~2 minutes.

> **Important:** For ESP32, you must use an **ESP32-S3** (not a standard ESP32 or ESP8266), because the S3 includes native USB-OTG hardware required to emulate a USB Keyboard & Absolute Mouse.

---

## Step 1: Flash the Firmware (One-Time Setup)

### Option A — Arduino IDE (Beginner-Friendly)
1. Open `phantomhid_firmware.ino` in **Arduino IDE**.
2. **For ESP32-S3:**
   - Install the `esp32` board package in Boards Manager.
   - Select **ESP32S3 Dev Module**.
   - Set **USB Mode → `USB-OTG (TinyUSB)`** and **USB CDC On Boot → `Disabled`** (so `Serial0` stays on the UART/COM port).
3. **For Raspberry Pi Pico:**
   - Install the `Raspberry Pi Pico/RP2040` (earlephilhower) board package.
   - Select **Raspberry Pi Pico**.
4. Plug the board into your laptop and click **Upload**.

### Option B — PlatformIO CLI
```bash
cd firmware/esp32s3_pico_hid
pio run -e esp32s3 -t upload
# or for Raspberry Pi Pico:
pio run -e pico -t upload
```

---

## Step 2: Connect the Cables

### ESP32-S3 DevKit (Dual USB-C Ports)
```text
[ PhantomHID Host Laptop ] ──(UART/COM USB-C)──> [ ESP32-S3 ] ──(USB-OTG Port)──> [ Target PC / HMI ]
```
- **UART / COM port** → Plug into your **PhantomHID Host Laptop** (`hardware-bridge` auto-detects it).
- **USB (OTG) port** → Plug into the **Target PC / HMI** (enumerates as USB Keyboard + Absolute Mouse).

### Raspberry Pi Pico
- **Micro-USB port** → Plug into the **Target PC / HMI**.
- **UART0 (`GP0` TX / `GP1` RX / `GND`)** → Connect via a USB-to-TTL adapter to your **PhantomHID Host Laptop**.

---

## Step 3: Switch to Live Hardware
Open `http://127.0.0.1:8000` and click **`[ LIVE HARDWARE ]`** in the top bar—`hardware-bridge` automatically detects the UVC capture card and the microcontroller COM port.
