# am8-mixer

Минималистичный аудиомикшер на Rust (eframe/egui) для Arch Linux / Hyprland (pactl / PipeWire-Pulse) с полупрозрачным оформлением и поддержкой фона.

> Собрано, настроено и задокументировано при участии AI-ассистента (Gemini).

## Установка
    cargo build --release
    install -Dm755 target/release/am8-mixer ~/.local/bin/am8-mixer
    install -Dm755 scripts/am8-mixer-toggle ~/.local/bin/am8-mixer-toggle

## Бинд в Hyprland
Добавьте в ~/.config/hypr/config/keybinds.lua:
    hl.bind("grave", hl.dsp.exec_cmd("/home/zyki/.local/bin/am8-mixer-toggle"))
и выполните hyprctl reload.
