# CURRENT STATE — audio-convert (Rust, Windows 11)

Дата среза: 08.12.2026 (этап 3 / §4.4: попап + конвертация ffmpeg проверены
end-to-end: CTRL+ЛКМ → попап → FLAC-файл создан, оригинал сохранён).
Проект: `d:\GitHub\M4A_OGG to FLAC`

> **ТОЧКА ПРОДОЛЖЕНИЯ (08.12.2026, ~16:00).** §4.4, автозапуск и код трея завершены.
> Сервис сам регистрируется в `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
> (значение `AudioConvert`, идемпотентно) и защищён single-instance-мьютексом
> `AudioConvertSingleInstance` (второй запуск молча выходит — проверено).
> Убрать автозапуск: `reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v AudioConvert /f`.
> **Трей (важный вывод 08.12.2026):** код корректен — `Shell_NotifyIconW(NIM_ADD)`
> возвращает TRUE, `GetIconInfo` валидна, `Shell_NotifyIconGetRect` даёт S_OK,
> но **shell не рисует иконку ни в трее, ни в меню скрытых значков (overflow)**. Контроль: даже штатный
> WinForms `NotifyIcon` из PowerShell (со стандартным message pump) на этой машине
> не появляется; иконка не появляется и с системной `IDI_APPLICATION`, и после
> рестарта `explorer.exe`. Причина — окружение: **Windows 11 26H2, сборка 26300
> (Insider)**; на форумах есть известная проблема «пропали значки трея после
> обновлений июля 2026» для 24H2/25H2/26H2 (legacy-трей заменён XAML-шеллом).
> Вывод: на «здоровом» шелле код заработает; на этой сборке ограничение ОС.
> В меню трея: ПКМ по иконке → «Выход» (PostQuitMessage). Проверено: регистрация,
> удаление (NIM_DELETE), окно-хост скрыто (WS_EX_TOOLWINDOW, −32000).
> Следующее: всё по ТЗ готово. ~~Проверка MP3/Отмены~~ — **СДЕЛАНО
> (08.12.2026):** E2E `_test\e2e5_mp3.ps1`: CTRL+ЛКМ → попап → клик MP3 →
> создан `real_test — копия.mp3` (ffprobe: format=mp3, 1.0 с), оригинал цел;
> клик «Отмена» → попап закрыт. ~~Чистка мусора~~ — **СДЕЛАНО:** удалены
> `_*.txt`, `_ffi_probe/`, устаревшие `_test/*.ps1`, логи/дампы; `.gitignore`
> дополнен; артефакты конвертации `_test/*.flac|*.mp3` из индекса убраны.
> Документация INSTRUCTION.md §3/§6/§7/§8 обновлена (трей/автозапуск закрыты,
> портативность ffmpeg задокументирована).
> **16:52 — exe переведён в GUI-режим** (`#![windows_subsystem = "windows"]`,
> коммит 6a35587): запуск двойным кликом/из автозапуска больше не даёт
> консольного окна — приложение висит в фоне как обычная программа.
> Отладочные режимы (--smoke/--scan/...) по-прежнему пишут в терминал:
> `attach_parent_console()` переподключается к консоли родителя, только если
> stdout недействителен (иначе не ломает пайпы тестовых скриптов).
> E2E после пересборки повторён успешно (MP3 + Отмена).
> Сборка: `cargo +stable-x86_64-pc-windows-gnu build --release` (перед
> пересборкой остановить запущенный сервис — exe блокируется). Сервис запущен;
> лог — `target\release\audio-convert.log`.

## 1. Стек технологий

- **Язык:** Rust, edition 2021.
- **Целевая ОС:** Windows 11 (x86_64).
- **GUI/Win32:** чистый Win32 FFI через `#[link(name="kernel32"/"user32")]`
  extern-декларации, **без crate `windows`** (удалён из Cargo.toml 07.12.2026).
- **Движок конвертации:** внешний **ffmpeg** (решение 07.12.2026). На машине:
  `D:\GitHub\ffmpeg\bin\ffmpeg.exe` (он же в PATH). Запуск подпроцессом
  (`CreateProcessW`/`std::process::Command`); при переносе — класть ffmpeg.exe
  рядом с бинарником или искать в PATH.
- **Сборка:** `cargo +stable-x86_64-pc-windows-gnu build --release` (gnu-тулчейн;
  msvc на этой машине сломан — нет link.exe). Профиль release:
  `opt-level="s"`, `lto=true`, `strip=true`.

## 2. Файлы проекта и их назначение

| Файл | Назначение / состояние |
|---|---|
| `Cargo.toml` | Манифест пакета `audio-convert`. **Работает** (без внешних зависимостей, release-профиль настроен). |
| `Cargo.lock` | Фиксация версий (после удаления crate `windows` будет пересобран при сборке). |
| `src/main.rs` | **Этап 2:** low-level хуки (KB+MS), детект CTRL+ЛКМ, проверка фокуса explorer.exe, детект элемента под курсором через UIA COM (чистый FFI: CLSID_CUIAutomation + vtable-вызовы), проверка расширения .m4a/.ogg/.aac. Режимы: сервис (без аргументов), `--smoke`, `--ua-probe`. Лог: `target\release\audio-convert.log`. |
| `INSTRUCTION.md` | Описание ТЗ, архитектуры и проблем окружения (создан, актуален). |
| `CURRENT_STATE.md` | Этот файл — промежуточный итог. |
| `_test/sample1..3.ogg` | Тестовые сэмплы, **по 7 байт — фейковые**. Настоящий тест: `_test/real_test.m4a` + `_test/real_test — копия.m4a` (1 с AAC) и результат `_test/real_test — копия.flac`. |
| `_test/*.ps1` | Тестовые скрипты: `e2e4.ps1` — полный E2E, `openexp.ps1`/`findexp.ps1` — окна Проводника; остальные устарели. Кириллицу в них не писать (PS 5.1 + BOM-less UTF-8 = ANSI). |
| `target/` | Артефакты cargo; **есть успешный release-сбор** `target\release\audio-convert.exe` (этап 2) и лог `audio-convert.log`. |
| Служебный мусор отладки | `build5.log`, `build6.log`, `diag*.txt`, `dlltest.txt`, `install_vs.ps1`, `probe_uia.ps1`, `rustup-init.exe`, пустой `kernel32.dll`, ~20 файлов `_*.txt`, `_win_cargo.toml`, `_listing.txt` — остатки диагностики окружения; **можно удалить**. |

## 3. Что уже реализовано из функционала

- Каркас cargo-проекта (пакет, зависимости, release-профиль) — на месте.
- Задокументированы проблемы сборки на этой машине (см. `INSTRUCTION.md` §4):
  - msvc-тулчейн: нет `link.exe` (не установлены VS Build Tools + C++ workload);
  - gnu-тулчейн: `dlltool.exe` падает с `CreateProcess` на raw-dylib импортах crate `windows-*`.
- **Проба чистого Win32 FFI (07.12.2026) — УСПЕХ:** создан отдельный мини-крейт
  `_ffi_probe/` (Cargo.toml + src/main.rs) без crate `windows`, только
  `#[link(name="kernel32")]` / `#[link(name="user32")]` extern-декларации.
  Собран командой
  `cargo +stable-x86_64-pc-windows-gnu build --release` (EXIT=0) и запущен:
  `GetTickCount64`, `GetComputerNameW`, `Beep` отработали, напечатан `PROBE_OK`.
  **Вывод: путь (б) из §4.1 подтверждён — приложение можно писать на чистом
  Win32 FFI без crate `windows`, gnu-тулчейн для этого годен.**
  `_ffi_probe/` — временная проба; после перехода проекта на FFI её можно удалить.
- **Скелет приложения на чистом FFI (07.12.2026) — этап 1 готов:**
  - из `Cargo.toml` удалён crate `windows`; проект собирается без внешних зависимостей;
  - `src/main.rs`: extern-декларации (kernel32/user32), регистрация глобальных
    low-level хуков `SetWindowsHookExW` (WH_KEYBOARD_LL + WH_MOUSE_LL), message
    pump ~500 мс (PeekMessage/Translate/Dispatch), unhook, вывод `SKELETON_OK`;
  - сборка и запуск УСПЕШНЫ:
    `cargo +stable-x86_64-pc-windows-gnu build --release` →
    `target\release\audio-convert.exe`, в выводе `hooks registered ... unhooked ...
    SKELETON_OK` (RUN_EXIT=0);
  - выбран движок конвертации: **внешний ffmpeg** (на машине
    `D:\GitHub\ffmpeg\bin\ffmpeg.exe`, он же в PATH).
- **Детект жеста CTRL+ЛКМ + файла под курсором (07.12.2026) — этап 2 готов:**
  - хук (WH_MOUSE_LL) при `WM_LBUTTONDOWN` с зажатым CTRL (`GetAsyncKeyState`)
    фиксирует координаты в атомиках; тяжёлую работу делает главный цикл
    (UIA-вызовы внутри hook-а опасны таймаутом ~300 мс); клик НЕ подавляется —
    Проводник выделяет файл как обычно;
  - проверка «фокус на Проводнике»: GetForegroundWindow →
    GetWindowThreadProcessId → OpenProcess(QUERY_LIMITED) →
    QueryFullProcessImageNameW → путь оканчивается на `explorer.exe`;
  - файл под курсором — через UIA COM на чистом FFI (без crate `windows`):
    `CoCreateInstance(CLSID_CUIAutomation)` → `ElementFromPoint(POINT)` →
    `GetCurrentPropertyValue(UIA_ControlType/Name)`; GUID и порядок vtable
    сверены по исходникам windows-0.101.0 из локального кэша cargo
    (`CUIAutomation=ff48dba4-…`, `IUIAutomation=30cbe57d-d9d0-452a-…`,
    ElementFromPoint — слот 7, GetCurrentPropertyValue — слот 10);
  - проверка расширения: `.m4a/.ogg/.aac` → «конвертировать», иначе игнор.
    Ограничение: UIA отдаёт имя как его показывает Проводник; если система
    скрывает расширения, имя придёт без расширения — полный путь уточнять
    на этапе §4 (всплывающее окно);
  - лог сервиса пишется в `audio-convert.log` рядом с exe;
  - **проверено end-to-end (07.12.2026):** сбор OK; `--smoke` → SKELETON_OK;
    `--ua-probe` нашёл окно `_test` и элемент «sample3.ogg» (ListItem);
    синтетический CTRL+клик в Проводнике → в логе
    `ЖЕСТ: CTRL+ЛКМ … элемент: «sample3.ogg» (ListItem) → ogg — конвертировать`;
  - режимы запуска: без аргументов — фоновый сервис (бесконечный pump);
    `--smoke` — самотест хуков; `--ua-probe` — проверка UIA на окне Проводника.
- **Всплывающее окошко + запуск ffmpeg (08.12.2026) — этап 3 / §4.4 готов:**
  - после вердикта «конвертировать» показывается layered-окошко
    (`WS_EX_POPUP | WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`,
    alpha 215 через SetLayeredWindowAttributes — **без DWM-blur**, принятое
    упрощение), класс `AudioConvertPopup`, 340×224, у клика;
    кнопки «Конвертировать в FLAC», «Конвертировать в MP3», «Отмена» рисуются
    GDI (без дочерних HWND), позиции кликов — по rect'ам кнопок;
  - конвертация в `std::thread::spawn`; статус приходит в окно через
    `PostMessageW(WM_APP_REFRESH=0x8001)`; окно перерисовывает статус;
  - полный путь файла: powershell.exe-хелпер с Shell COM
    (`Shell.Application.Windows()` → окно по HWND → `SelectedItems()`),
    HWND окна Проводника запоминается на этапе жеста — устойчиво к скрытым
    расширениям;
  - ffmpeg: сначала `D:\GitHub\ffmpeg\bin\ffmpeg.exe`, иначе PATH; аргументы
    `-hide_banner -loglevel error -y -i <src> <dst>`; `CREATE_NO_WINDOW`;
    результат — в папке оригинала, оригинал не трогается;
  - **проверено end-to-end (08.12.2026):** настоящий AAC
    (`_test\real_test — копия.m4a`, 9667 байт, 1 с) → CTRL+ЛКМ (синтетика
    mouse_event) в Проводнике → попап → клик по «Конвертировать в FLAC» →
    лог `конвертация завершена: ...real_test — копия.flac` (60724 байта;
    ffprobe: format=flac, duration=1.0); оригинал сохранён;
  - грабли, исправленные по ходу: (1) порядок полей `WNDCLASSEXW` — hIcon
    идёт сразу после hInstance (до hCursor), иначе RegisterClassExW даёт
    GetLastError=87 и попап не появляется; (2) проверка «передний процесс =
    explorer.exe» needing ~400 мс grace-период после клика (Проводник
    активируется с задержкой); (3) для тестовой инъекции — только mouse_event
    с MOUSEEVENTF_ABSOLUTE (SendInput-кнопки в этой среде не доходят до хука);
    (4) в .ps1-скриптах не писать кириллицу (PS 5.1 читает BOM-less UTF-8 как
    ANSI) — искать в логе/окнах по ASCII-признакам;
  - отладочные режимы оставлены: `--probe-grid` (сетка по окну Проводника),
    `--scan x0 y0 x1 y1 step` (скан региона экрана через ElementFromPoint);
  - E2E-скрипты в `_test/` (после чистки 08.12.2026): `e2e4.ps1` (полный цикл
    FLAC: фокус окна → CTRL+клик → попап → клик FLAC → проверка),
    `e2e5_mp3.ps1` (MP3 + Отмена: скан региона `--scan` для поиска файла,
    CTRL+клик → MP3 → проверка ffprobe → Отмена), `openexp.ps1` (открыть
    `_test` в Проводнике, переместить в (1160,40), захватить фокус),
    `findexp.ps1` (список окон Проводника). Устаревшие скрипты удалены.
- **Остаётся функционал (мелочи):** проверка MP3/Отмены (код тот же, низкий
  риск), чистка мусора в корне, автзапуск/трей (открытый вопрос).

## 4. Следующие задачи (ближайшие 3–4)

1. ~~Решить проблему сборки~~ — **РЕШЕНО (07.12.2026):** выбранный путь —
   (б) чистый Win32 FFI без crate `windows`; работоспособность подтверждена
   пробой `_ffi_probe` (см. §3). Сборка:
   `cargo +stable-x86_64-pc-windows-gnu build --release`.
   Осталось: убрать зависимость `windows = "0.101.0"` из `Cargo.toml`
   основного проекта при переходе на FFI.
2. ~~Выбрать движок конвертации~~ — **РЕШЕНО (07.12.2026): внешний ffmpeg**
   (на машине: `D:\GitHub\ffmpeg\bin\ffmpeg.exe`, в PATH). Запускать подпроцессом;
   при переносе бинарника на другой ПК — класть ffmpeg.exe рядом или искать в PATH.
3. ~~Переписать `src/main.rs` на чистый Win32 FFI + детект CTRL+ЛКМ/файла~~ —
   **РЕШЕНО (07.12.2026):** этап 1 (скелет) и этап 2 (жест + UIA + расширение)
   готовы и проверены, включая E2E-тест с синтетическим кликом (см. §3).
   Примечание на будущее: полный путь файла под курсором (на случай скрытых
   расширений Проводника) уточнять в §4 — вариант: имя из UIA + обход папки,
   либо Shell COM.
4. ~~Сделать всплывающее окошко выбора формата + ffmpeg~~ — **РЕШЕНО
   (08.12.2026):** готово и проверено end-to-end (см. §3). Отклонения от
   плана: DWM-blur не делался (просто alpha 215 через
   SetLayeredWindowAttributes); путь файла — powershell-хелпер Shell COM
   (устойчив к скрытым расширениям).
5. Убрать служебный мусор из корня (включая `_ffi_probe/`, `build*.log`,
   `_*.txt`, устаревшие `_test/*.ps1`) и решить вопрос автзапуска/трея
   (открытый вопрос §7 INSTRUCTION.md). Настоящие файлы в `_test/` уже есть
   (real_test.m4a и «real_test — копия.m4a»).
   - ~~Автзапуск~~ — **СДЕЛАНО (08.12.2026):** сервис регистрируется в
     HKCU\Run (`AudioConvert`), single-instance-мьютекс, проверено.
   - ~~Иконка в трее~~ — **КОД ГОТОВ (08.12.2026):** Shell_NotifyIconW +
     скрытое окно-хост, ПКМ → «Выход», NIM_DELETE при выходе. Регистрация
     проходит (NIM_ADD=TRUE), но на этой машине (Win11 26H2, сборка 26300
     Insider) shell не показывает сторонние значки трея вообще — подтверждено
     контрольным WinForms-тестом и рестартом explorer (см. «ТОЧКУ ПРОДОЛЖЕНИЯ»).
     На стабильных сборках должно работать как есть.
   - ~~Проверка MP3/Отмены~~ — **СДЕЛАНО (08.12.2026):** E2E `_test\e2e5_mp3.ps1`
     — MP3 создаётся валидным (ffprobe: format=mp3), «Отмена» закрывает попап.
   - ~~Чистка мусора~~ — **СДЕЛАНО (08.12.2026):** корень и `_test/` подчищены,
     `.gitignore` дополнен, INSTRUCTION.md обновлён. Все задачи ТЗ закрыты.