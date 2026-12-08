# E-DRA EM624 Manual

Open-source Rust tools for the E-DRA EM624 wired mouse (USB `1BCF:08B8`). This is a reverse-engineering project, not a vendor product. Some features are unfinished or unverified, and the pages say so.

The workspace builds three programs:

- `em624-config`: desktop GUI.
- `em624-cli`: command-line tool with an embedded `diag` suite.
- `em624-driver`: optional local daemon. The GUI and CLI talk to it over a Unix socket (Linux) or named pipe (Windows) and fall back to direct USB.

## Setup and use

- [Installation and Linux udev](installation.md)
- [DPI, lighting, and button setup](configuration.md)
- [Typography](typography.md)
- [Window sizing](window-sizing.md)
- [Troubleshooting and recovery](troubleshooting.md)
- [Frequently asked questions](faq.md)

## Technical reference

- [Driver internals](driver-internals.md)
- [Hardware](hardware.md)
- [USB HID protocol](protocol.md)
- [Onboard profile format](memory-map.md)
- [Macro bytecode](macros.md)
- [Command-line reference](cli-reference.md)
