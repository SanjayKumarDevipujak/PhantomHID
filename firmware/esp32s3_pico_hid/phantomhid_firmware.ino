/*
 * PhantomHID USB HID Bridge Firmware (ESP32-S3 / Raspberry Pi Pico)
 *
 * Receives compact ASCII commands over UART/Serial (115200 baud) from hardware-bridge:
 *   M,<hx>,<hy>,<CLICK|DBLCLICK|RCLICK|MOVE>,<LEFT|RIGHT>
 *     - hx, hy: 0..32767 absolute USB mouse coordinates
 *   K,<KEY_NAME>
 *     - e.g. F2, F10, F12, ESC, ENTER, DEL, TAB, UP, DOWN, LEFT, RIGHT, CTRL+ALT+DEL
 *   T,<TEXT>
 *     - Types literal ASCII text string
 *   P
 *     - Handshake ping -> replies "PONG\n"
 */

#if defined(ARDUINO_ARCH_ESP32)
  #include "USB.h"
  #include "USBHIDKeyboard.h"
  #include "USBHIDMouse.h"
  USBHIDKeyboard Keyboard;
  USBHIDMouse Mouse;
  #define CMD_SERIAL Serial0  // Hardware UART0 (or Serial if CDC-on-boot is disabled)
#else
  // Raspberry Pi Pico (earlephilhower/arduino-pico core with TinyUSB)
  #include <Keyboard.h>
  #include <Mouse.h>
  #define CMD_SERIAL Serial1  // UART0 GP0/GP1 (or Serial if using USB-CDC + separate USB-HID)
#endif

String inputLine = "";

void setup() {
  CMD_SERIAL.begin(115200);

#if defined(ARDUINO_ARCH_ESP32)
  Keyboard.begin();
  Mouse.begin();
  USB.begin();
#else
  Keyboard.begin();
  Mouse.begin();
#endif

  CMD_SERIAL.println("PHANTOMHID_READY");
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

    int hx = cmd.substring(2, c1).toInt();
    int hy = cmd.substring(c1 + 1, c2).toInt();
    String action = cmd.substring(c2 + 1, c3);
    String button = cmd.substring(c3 + 1);

    // Map 0..32767 to relative/screen delta or absolute depending on core support
    // Note: For true absolute HID descriptor on Pico/ESP32-S3, use TinyUSB Absolute Mouse report.
    int8_t dx = constrain((hx - 16384) / 256, -127, 127);
    int8_t dy = constrain((hy - 16384) / 256, -127, 127);
    Mouse.move(dx, dy);

    if (action == "CLICK") {
      Mouse.click(button == "RIGHT" ? MOUSE_RIGHT : MOUSE_LEFT);
    } else if (action == "DBLCLICK") {
      Mouse.click(MOUSE_LEFT);
      delay(60);
      Mouse.click(MOUSE_LEFT);
    } else if (action == "RCLICK") {
      Mouse.click(MOUSE_RIGHT);
    }
    CMD_SERIAL.println("OK,MOUSE");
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
