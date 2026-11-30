# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project largely adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.3] - 2026-11-30

### Fixed

- Networking: Packets no longer get stuck in a queue in high traffic situations

## [0.2.2] - 2026-11-28

### Changed

- Commands: Allow to carry custom state
- CoAP: Request /jelly/* resources only after discovering them

### Added

- Commands: Introduce `edit` command
- CoAP: Recognize Ariel's CBOR (impl-info) for device information (ariel-os/ariel-os#2417)
- CLI: Allow to select the baud rate

### Fixed

- CoAP: No longer emit duplicated message IDs in certain situations (#77)
- CoAP: Removed one .unwrap() on parsing errors in .well-known/core
- Networking: On macOS, Handle TUN creation gracefully, give better errors
- Chore: Fix typos and spelling mistakes

### Removed

- Commands: `ps`, `memread` and `saul` removed as poorly implemented and without any users

## [0.2.1] - 2026-03-18

### Changed

- Published the sub-crate `rataui_widget_scrolling` to crates.io, as Jellys latest release can not be published if the sub-crate is not published as well.

## [0.2.0] - 2026-03-17

### Added

- CLI/TUI: Let users specify the color theme of the TUI
- TUI: Allow infinite backlog with smooth scrolling
- Tests: Added simple TUI rendering tests, including behaviour based on user input
- UX: Concretize user instructions when working with TUN interfaces

### Fixed

- Fix: Pass known diagnostic commands with their arguments
- Fix: Clear user input after committing (request TUI re-rendering)

### Changed

- Chore: Internal refactoring, depenendy updates, major performance improvements
- CLI: Clarify usage & descriptions of headless modes
- CoAP: Try to display undeclared payloads as UTF-8, fall back to hex dump
- TUI: Prettify packet log display

## [0.1.1] - 2026-01-13

### Added

- CoAP: Respond to requests with 4.04 rather than ignoring them
- CoAP: Respond to separate responses and other with RST
- TUI: Respect the users terminal theme (light- / darkmode) in chosen TUI colors
- TUI: Prints one of the IP addresses (if any) of the attached network interface

### Fixed

- Networking: Can attach to existing interfaces

### Removed

- Networking: Jelly can no longer create tun interfaces

## [0.1.0] - 2025-12-24

Initial release.