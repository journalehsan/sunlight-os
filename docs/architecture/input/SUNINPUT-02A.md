# SUNINPUT-02A · Smart Bar language selector

**Partial native qualification.** The [SunBus report](../sunbus/SUNBUS-01.md)
records the installed build identities, desktop evidence and limitations.
The [ledger](SUNINPUT-02A-results.json) tracks selector coverage separately.

The Smart Bar has a separate language target next to the clock. Opening it
queries sunlight-kbd. Rows follow enabled order and show the compiled variant.
A dot identifies the current layout independently of keyboard focus. Use
Up, Down, Enter or Escape, or select a row with the pointer. Keyboard Settings
opens the same page as `settings --page keyboard`. The selector holds a
presentation snapshot. It cannot change the enabled set or the default.

The desktop test added Persian from Control Panel, switched with Left Alt and
Shift, then selected English in the popup. The Smart Bar changed from FA to EN
and the settings marker returned to English. Configuring Super+Space worked
without a restart. Hosted checks also cover plain Space and the Alt release
needed by the desktop window switcher. Popup keyboard-only navigation,
physical hardware, low resolution and a second independent graphical seat
remain unqualified.

![Ordered layout rows and the active variant](../sunbus/layouts.png)

![English after immediate selection](../sunbus/english.png)
