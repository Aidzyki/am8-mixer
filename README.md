<div align="center">

<img src="assets/banner.svg" alt="KRUL // AM8 MIXER Banner" width="100%" />

<br/>

![Linux](https://img.shields.io/badge/OS-Linux-111827?style=for-the-badge&logo=linux&logoColor=white)
![Rust](https://img.shields.io/badge/Core-Rust-111827?style=for-the-badge&logo=rust&logoColor=orange)
![Audio](https://img.shields.io/badge/Audio-PipeWire%20%2F%20PulseAudio-111827?style=for-the-badge&color=22d3ee)
![Hyprland](https://img.shields.io/badge/WM-Hyprland%20Float-111827?style=for-the-badge&color=4ade80)
![License](https://img.shields.io/badge/License-MIT-111827?style=for-the-badge)

**Компактный стримерский аудиопульт для Linux (в пару к Clipper).**  
Быстрый mute микрофона и эфира, громкость 0–150%, переброс звука приложений по каналам и выбор дефолтных устройств в одном окне.

[Зачем нужен](#-что-это-вообще-такое) • [Как скачать и собрать](#-как-скачать-и-собрать-пошагово) • [Интерфейс и кнопки](#-как-пользоваться) • [Hyprland Float](#-настройка-float-в-hyprland) • [Отказ от ответственности](#-отказ-от-ответственности)

</div>

---

## 🎯 Что это вообще такое?

На стриме постоянно нужно быстро приглушить микрофон, выключить музыку ради DMCA или перекинуть звук игры/Discord на другой канал — без открытия громоздких микшеров.

<div align="center">
  <img src="assets/workflow.svg" alt="Как работает KRUL // AM8 MIXER" width="100%" />
</div>

### Что умеет пульт
* **Три кнопки эфира сверху:** `MIC LIVE / MUTED`, `MASTER ON / MUTED` и `MUTE APPS` (одним кликом глушит все играющие приложения).
* **Роутинг приложений (`→ Вывод`):** у каждого потока (Spotify, игра, браузер, Discord) можно выбрать выход на лету.
* **Дефолтные устройства (`★`):** выбор основного выхода и микрофона прямо с карточки.
* **Фильтры вкладок:** `ALL`, `APPS`, `OUTPUTS`, `MICS` — не нужно листать лишнее.
* **Свой фон:** можно подложить картинку в `~/.local/share/am8-mixer/bg.png` — она ляжет лёгким фоном под интерфейс.

---

## 🚀 Как скачать и собрать (пошагово)

> [!TIP]
> Нужен рабочий `pactl` (PipeWire с `pipewire-pulse` или PulseAudio) и установленный Rust (`cargo`).

### Шаг 1. Клонируй репозиторий и собери релиз

```bash
git clone https://github.com/Aidzyki/am8-mixer.git ~/projects/am8-mixer-repo
cd ~/projects/am8-mixer-repo
cargo build --release
```

### Шаг 2. Установи бинарник и скрипт переключения

```bash
mkdir -p ~/.local/bin
cp target/release/am8-mixer ~/.local/bin/am8-mixer
chmod +x ~/.local/bin/am8-mixer
```

Если используешь toggle-скрипт для горячей клавиши:

```bash
cat <<'EOF' > ~/.local/bin/am8-mixer-toggle
#!/usr/bin/env bash
if pgrep -x am8-mixer >/dev/null 2>&1; then
  pkill -x am8-mixer
  exit 0
fi
exec /home/zyki/.local/bin/am8-mixer
EOF
chmod +x ~/.local/bin/am8-mixer-toggle
```

---

## 🎛️ Как пользоваться

<div align="center">
  <img src="assets/mixer_preview.svg" alt="Превью окна KRUL // AM8 MIXER" width="72%" />
</div>

### Шпаргалка по элементам и командам

| Элемент / команда | Что делает |
| :--- | :--- |
| `MIC LIVE / MUTED` | Переключает mute для `@DEFAULT_SOURCE@` |
| `MASTER ON / MUTED` | Переключает mute для `@DEFAULT_SINK@` |
| `MUTE APPS` | Мутит или размучивает все активные `sink-inputs` |
| `→ Вывод` | Переносит приложение на выбранный выход (`pactl move-sink-input`) |
| `★` | Делает устройство выводом или микрофоном по умолчанию |
| `am8-mixer-toggle` | Открывает окно микшера или закрывает, если уже запущено |

---

## 🪟 Настройка float в Hyprland

Для **Hyprland 0.57+** с конфигом `~/.config/hypr/hyprland.lua`:

```lua
-- KRUL // AM8 MIXER floating window
hl.window_rule({
    name = "am8-mixer-float",
    match = { title = "^am8-mixer$" },
    float = true,
    pin = true,
    center = true,
    size = { 520, 620 },
})
```

И бинд в `keybinds.lua`:

```lua
hl.bind(mainMod .. " + grave", hl.dsp.exec_cmd("/home/zyki/.local/bin/am8-mixer-toggle"))
```

---

## ⚠️ Отказ от ответственности

> [!CAUTION]
> **Автор не несёт никакой ответственности** за любые возможные ошибки, баги, сбои роутинга звука, зависания, потерю настроек или любые другие последствия использования этого репозитория.  
> Весь этот проект, код, сборка и документация были написаны с помощью **Gemini Neon на максимальном уровне** — вы используете всё это исключительно на свой страх и риск.
