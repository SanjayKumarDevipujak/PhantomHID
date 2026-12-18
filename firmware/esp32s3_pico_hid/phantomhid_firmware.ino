/*
 * PhantomHID USB HID Bridge Firmware (ESP32-S3 / Raspberry Pi Pico)
 * True Absolute Mouse (0..32767) + USB Keyboard
 *
 * Receives compact ASCII commands over UART/Serial (115200 baud) from hardware-bridge:
 *   M,<hx>,<hy>,<CLICK|DBLCLICK|RCLICK|MOVE>,<LEFT|RIGHT>
 *     - hx, hy: 0..32767 absolute USB mouse coordinates (0,0 = top-left; 32767,32767 = bottom-right)
 *   K,<KEY_NAME>
 *     - e.g. F2, F10, F12, ESC, ENTER, DEL, TAB, UP, DOWN, LEFT, RIGHT, CTRL+ALT+DEL
 *   T,<TEXT>
 *     - Types literal ASCII text string
 *   P
 *     - Handshake ping -> replies "PONG\n"
 */

#if defined(ARDUINO_ARCH_ESP32)
  #include "USB.h"
  #include "USBHID.h"
  #include "USBHIDKeyboard.h"

  USBHID HID;
  USBHIDKeyboard Keyboard;

  #define REPORT_ID_ABSMOUSE 0x03
  #define CMD_SERIAL Serial0

  // Custom HID Report Descriptor for 16-bit Absolute Mouse (0..32767)
  static const uint8_t abs_mouse_report_desc[] = {
    0x05, 0x01,        // Usage Page (Generic Desktop)
    0x09, 0x02,        // Usage (Mouse)
    0xA1, 0x01,        // Collection (Application)
    0x85, REPORT_ID_ABSMOUSE,
    0x09, 0x01,        //   Usage (Pointer)
    0xA1, 0x00,        //   Collection (Physical)
    0x05, 0x09,        //     Usage Page (Button)
    0x19, 0x01,        //     Usage Minimum (Button 1)
    0x29, 0x03,        //     Usage Maximum (Button 3)
    0x15, 0x00,        //     Logical Minimum (0)
    0x25, 0x01,        //     Logical Maximum (1)
    0x95, 0x03,        //     Report Count (3)
    0x75, 0x01,        //     Report Size (1)
    0x81, 0x02,        //     Input (Data,Var,Abs)
    0x95, 0x01,        //     Report Count (1)
    0x75, 0x05,        //     Report Size (5)
    0x81, 0x03,        //     Input (Const,Var,Abs)
    0x05, 0x01,        //     Usage Page (Generic Desktop)
    0x09, 0x30,        //     Usage (X)
    0x09, 0x31,        //     Usage (Y)
    0x15, 0x00,        //     Logical Minimum (0)
    0x26, 0xFF, 0x7F,  //     Logical Maximum (32767)
    0x75, 0x10,        //     Report Size (16)
    0x95, 0x02,        //     Report Count (2)
    0x81, 0x02,        //     Input (Data,Var,Abs) - Absolute coordinates
    0xC0,              //   End Collection
    0xC0               // End Collection
  };

  class PhantomAbsMouse : public USBHIDDevice {
  public:
    PhantomAbsMouse() {
      static bool initialized = false;
      if (!initialized) {
        initialized = true;
        HID.addDevice(this, sizeof(abs_mouse_report_desc));
      }
    }
    void begin() { HID.begin(); }
    uint16_t _onGetDescriptor(uint8_t* buffer) override {
      memcpy(buffer, abs_mouse_report_desc, sizeof(abs_mouse_report_desc));
      return sizeof(abs_mouse_report_desc);
    }
    void sendState(uint8_t buttons, uint16_t x, uint16_t y) {
      uint8_t report[5];
      report[0] = buttons & 0x07;
      report[1] = x & 0xFF;
      report[2] = (x >> 8) & 0xFF;
      report[3] = y & 0xFF;
      report[4] = (y >> 8) & 0xFF;
      HID.SendReport(REPORT_ID_ABSMOUSE, report, sizeof(report));
    }
  };

  PhantomAbsMouse AbsMouse;
#else
  // Raspberry Pi Pico (earlephilhower/arduino-pico core with native MouseAbsolute)
  #include <Keyboard.h>
  #include <MouseAbsolute.h>
  #define CMD_SERIAL Serial1
#endif

String inputLine = "";

void setup() {
  CMD_SERIAL.begin(115200);

#if defined(ARDUINO_ARCH_ESP32)
  Keyboard.begin();
  AbsMouse.begin();
  USB.begin();
#else
  Keyboard.begin();
  MouseAbsolute.begin();
#endif

  CMD_SERIAL.println("PHANTOMHID_READY_ABS");
}

void loop() {
  while (CMD_SERIAL.available() > 0) {
    char c = (char)CMD_SERIAL.read();
    if (c == '\n') {
      inputLine.trim();
      if (inputLine.length() > 0) {
        processCommand(inputLine);
      }
      inputLine = "";
    } else if (c != '\r') {
      inputLine += c;
    }
  }
}

void moveAndClickAbsolute(uint16_t hx, uint16_t hy, const String& action, const String& button) {
  uint16_t cx = min<uint16_t>(hx, 32767);
  uint16_t cy = min<uint16_t>(hy, 32767);

#if defined(ARDUINO_ARCH_ESP32)
  uint8_t btnMask = (button == "RIGHT") ? 0x02 : 0x01;
  AbsMouse.sendState(0x00, cx, cy);
  delay(15);

  if (action == "CLICK") {
    AbsMouse.sendState(btnMask, cx, cy);
    delay(35);
    AbsMouse.sendState(0x00, cx, cy);
  } else if (action == "DBLCLICK") {
    for (int i = 0; i < 2; i++) {
      AbsMouse.sendState(0x01, cx, cy);
      delay(30);
      AbsMouse.sendState(0x00, cx, cy);
      delay(50);
    }
  } else if (action == "RCLICK") {
    AbsMouse.sendState(0x02, cx, cy);
    delay(35);
    AbsMouse.sendState(0x00, cx, cy);
  }
#else
  MouseAbsolute.move(cx, cy, 0);
  delay(15);

  if (action == "CLICK") {
    MouseAbsolute.click(button == "RIGHT" ? MOUSE_RIGHT : MOUSE_LEFT);
  } else if (action == "DBLCLICK") {
    MouseAbsolute.click(MOUSE_LEFT);
    delay(60);
    MouseAbsolute.click(MOUSE_LEFT);
  } else if (action == "RCLICK") {
    MouseAbsolute.click(MOUSE_RIGHT);
  }
#endif
}

void processCommand(const String& cmd) {
  if (cmd == "P") {
    CMD_SERIAL.println("PONG");
    return;
  }

  if (cmd.startsWith("T,")) {
    String text = cmd.substring(2);
    Keyboard.print(text);
    CMD_SERIAL.println("OK,TYPE");
    return;
  }

  if (cmd.startsWith("K,")) {
    String key = cmd.substring(2);
    key.toUpperCase();
    sendSpecialKey(key);
    CMD_SERIAL.println("OK,KEY");
    return;
  }

  if (cmd.startsWith("M,")) {
    // Format: M,hx,hy,ACTION,BUTTON
    int c1 = cmd.indexOf(',', 2);
    int c2 = cmd.indexOf(',', c1 + 1);
    int c3 = cmd.indexOf(',', c2 + 1);
    if (c1 < 0 || c2 < 0 || c3 < 0) return;

    uint16_t hx = (uint16_t)cmd.substring(2, c1).toInt();
    uint16_t hy = (uint16_t)cmd.substring(c1 + 1, c2).toInt();
    String action = cmd.substring(c2 + 1, c3);
    String button = cmd.substring(c3 + 1);

    moveAndClickAbsolute(hx, hy, action, button);
    CMD_SERIAL.println("OK,MOUSE_ABS");
  }
}

void sendSpecialKey(const String& key) {
  if (key == "CTRL+ALT+DEL") {
    Keyboard.press(KEY_LEFT_CTRL);
    Keyboard.press(KEY_LEFT_ALT);
    Keyboard.press(KEY_DELETE);
    delay(80);
    Keyboard.releaseAll();
    return;
  }
  if (key == "ALT+F4") {
    Keyboard.press(KEY_LEFT_ALT);
    Keyboard.press(KEY_F4);
    delay(80);
    Keyboard.releaseAll();
    return;
  }

  uint8_t code = 0;
  if (key == "ENTER" || key == "RETURN") code = KEY_RETURN;
  else if (key == "ESC" || key == "ESCAPE") code = KEY_ESC;
  else if (key == "TAB") code = KEY_TAB;
  else if (key == "DEL" || key == "DELETE") code = KEY_DELETE;
  else if (key == "BACKSPACE") code = KEY_BACKSPACE;
  else if (key == "UP") code = KEY_UP_ARROW;
  else if (key == "DOWN") code = KEY_DOWN_ARROW;
  else if (key == "LEFT") code = KEY_LEFT_ARROW;
  else if (key == "RIGHT") code = KEY_RIGHT_ARROW;
  else if (key == "F1") code = KEY_F1;
  else if (key == "F2") code = KEY_F2;
  else if (key == "F10") code = KEY_F10;
  else if (key == "F12") code = KEY_F12;

  if (code != 0) {
    Keyboard.press(code);
    delay(50);
    Keyboard.release(code);
  } else if (key.length() == 1) {
    Keyboard.write(key[0]);
  }
}
