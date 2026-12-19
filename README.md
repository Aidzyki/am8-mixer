# am8-mixer

![Rust](https://img.shields.io/badge/Rust-000000?style=flat&logo=rust&logoColor=white)
![Arch Linux](https://img.shields.io/badge/Arch_Linux-1793D1?style=flat&logo=archlinux&logoColor=white)
![Hyprland](https://img.shields.io/badge/Hyprland-58E1FF?style=flat&logo=wayland&logoColor=black)
![License: MIT](https://img.shields.io/badge/License-MIT-white.svg?style=flat)

Минималистичный аудиомикшер на **Rust (`eframe`/`egui`)** для Arch Linux и Hyprland.
Управляет громкостью и mute приложений и микрофона (Fifine AM8) через `pactl` (PipeWire / PulseAudio), поддерживает полупрозрачность и кастомный монохромный фон.

> Код, вспомогательные скрипты и документация собраны при участии AI-ассистента (Gemini).

## Возможности
- Регулировка громкости и mute для отдельных приложений и микрофона.
- Лёгкий интерфейс на `eframe`/`egui` с полупрозрачным оформлением.
- Опциональный фон (`~/.local/share/am8-mixer/bg.png`).
- Быстрый вызов/скрытие через скрипт `scripts/am8-mixer-toggle`.

## Установка

    cargo build --release
    install -Dm755 target/release/am8-mixer ~/.local/bin/am8-mixer
    install -Dm755 scripts/am8-mixer-toggle ~/.local/bin/am8-mixer-toggle

## Горячая клавиша в Hyprland
Добавьте в `~/.config/hypr/config/keybinds.lua`:

    hl.bind("grave", hl.dsp.exec_cmd("/home/zyki/.local/bin/am8-mixer-toggle"))

Затем перезагрузите конфиг:

    hyprctl reload

## Лицензия
Проект распространяется под лицензией [MIT](LICENSE).
