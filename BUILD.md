# Сборка тестовой версии

Проверенная среда - Linux x86_64, stable Rust 1.101.0, GNU MinGW-w64 x64 с windres. Исходники включают Cargo.lock и готовые темы. Python для запуска приложения не нужен.

```sh
rustup target add x86_64-pc-windows-gnu
cargo fmt --check
cargo test --release --locked
cargo build --release --locked
bash tools/build-windows.sh --video-probe
bash tools/build-windows.sh
cargo run --release --locked -- --bench
```

В Ubuntu 24.04 для повторения окружения GitHub Actions можно распаковать MinGW в отдельный каталог. После обновления списков пакетов запустите в Bash из корня проекта перед сборкой Windows.

```sh
toolchain_dir=$(mktemp -d)
bash tools/prepare-mingw.sh "$toolchain_dir"
export PATH="$toolchain_dir/usr/bin:$PATH"
```

Сценарий сборки проверяет выбор LLD и таблицу релокаций каждого EXE. Системный вариант MinGW может выбрать другой компоновщик. При ошибке выбора LLD используйте отдельный каталог, как показано выше.

Для Windows используйте tools/build-windows.sh из корня проекта в Linux x86_64 с MinGW, Bash и rust-lld из комплекта Rust. В alpha.1 компоновщик добавил HIGHLOW к смещениям локальных данных потока (TLS). При смене базового адреса EXE на Windows 11 приложение падало до main. Скрипт выбирает LLD, сохраняет ASLR и проверяет итоговый файл через tools/check-windows.sh. Запустите собранный тестовый EXE на Windows рядом с WebView2Loader.dll. Перед выпуском отдельно проверьте видимость окна и кнопок.

При первой команде сборки Windows скопируйте готовый target/CJGUN-Encoder-Probe.exe под именем CJGUN-Video.exe в папку выпуска. Он содержит диагностику и режим --stream для дочернего процесса. Сборка окна идёт второй, так как Cargo пишет обе версии в один каталог. Используйте пару файлов из одной версии исходников.

В папку выпуска положить бинарник cjgun-display.exe под именем CJGUN-Display.exe, x64 WebView2Loader.dll из Microsoft.Web.WebView2 1.0.2592.51, themes, README, CHECKS, CREDITS и notices с OFL. Не смешивать x86, x64 и ARM64.

## Разделение работы

Рабочий поток Rust опрашивает датчики, хранит фон, растеризованные символы и историю графиков. src/output.rs обслуживает USB отдельно. Пока передача в работе, на следующую остаётся только свежий кадр. Если нажата остановка, после текущего обмена панель освобождается. Для медленных NVML PCIe и локальных дисков используются отдельные потоки по запросу с ограничением частоты и одной ожидающей выборкой. Профиль датчиков общий для текущего пользователя Windows. При совпадении отображаемых значений и истории кадр не строится. При изменении пересобирается весь кадр. Программа не копит очередь картинок. Встроенное окно получает состояние и готовый кадр по локальной схеме Wry. HTTP-порт не открывается. Сеть для работы не нужна.

Команда --render THEME OUT.png выдаёт картинку в ориентации дизайна с тестовыми данными. Команда --wire THEME OUT выдаёт закодированный кадр 480x1920 на фиксированных тестовых показаниях. Тип содержимого определяется по сигнатуре. Обе команды работают без USB. Режим --bench отдельно измеряет отрисовку, поворот и кодирование. Время USB и работа окна в эти измерения не входят.

Режим «Кадры» использует RGBA PNG до 524288 байт. Это консервативный порог из режима auto CLI. Если тема его превысила, до следующего выбора темы используется JPEG до 1000000 байт. Перед первым JPEG отправляется прозрачный слой. Программа проверяет размер ответа, номер команды и статус. При неподтверждённом обмене освобождает USB. При подключении считываются оставшиеся ответы до паузы 80 мс. Пустые пакеты между подтверждениями пропускаются. На чтение одного ответа отведено до 2 секунд и 32 чтений. Проверять отдельно на других ревизиях.

## Тестовый экспорт конструктора

constructor/site.patch применяется из корня отдельной тестовой копии cjgun-site. Рядом с её sborka.py разместить constructor/export_display.py. Альтернатива - создать пустой маркер .display-test в папке копии конструктора и один раз запустить tools/site_test.py с путём этой папки. Применяется один способ. Копия должна содержать исходные шрифты, фоны, PHP-ресурсы и Python Pillow. Нужна поддержка mbstring. Изменения в рабочей версии сайта для тестирования не требуются.

В тестовой копии запускается PHP на 127.0.0.1:19481. POST с target=display и mode=full формирует только display.cjtheme, старый формат выбирается по умолчанию. Вкладка видео экспортирует статичный постер для этой альфы. В архиве есть только модуль и патч, без материалов каталога.

```sh
python3 tests/constructor.py target/release/cjgun-display ./checks
SITE=1 bash tests/check-ui.sh target/release/cjgun-display ./checks
```

Для UI-теста установить Playwright с Chromium и совместимый Node.js. Без переменной SITE проверяется только приложение. Страница теста использует образцы показаний и имитацию команд, реальные кадры выдаёт Rust. Тест никогда не управляет физическим USB.

## Данные и темы

Список показателей и единиц в src/metrics.rs. Системные источники в src/host.rs и src/nvml.rs. Встроенная тема «Телеметрия» использует CAP_0..CAP_7 для названий и SLOT_0..SLOT_7 для значений и графиков. Их привязки хранятся отдельно от темы. Генератор tools/telemetry.py использует Pillow. Интерфейс получает снимок данных из Rust, без запуска внешних команд. Кнопка «Один кадр» и поток требуют отдельного подтверждения.

## Дальнейшее развитие

Оставить USB и датчики в нативном слое. Для одновременного запуска с Monitor рассмотреть единый источник измерений через локальный IPC с версией протокола и отдельным режимом для автономной работы. Для сайта вынести рендерер в библиотеку без Win32 и nusb, затем собрать в WebAssembly. Интеграция с Monitor и WebAssembly в эту сборку не входят.

## Передача видео

Окно запускает CJGUN-Video.exe с аргументами --stream gpu или --stream cpu и пределом частоты. Данные идут по анонимным каналам с длиной сообщения u32 LE. Процессу достаточно номера темы, ориентации, поворота, интервала, снимка датчиков признака чёрного фона и выбранного фона. Пустое сообщение означает промежуточный кадр. Кодировщик использует NV12 в полном диапазоне 0..255, возвращает H.264 Annex B. Родитель проверяет размер и первый ключевой кадр. WinUSB остаётся у процесса Display. Команды 122, 121 и 123 выполняют опрос очереди, передачу блоков и завершение потока. Подробности в src/panel.rs. Измерение скорости по USB не учитывает задержку декодирования экрана.

## Тест H.264 без панели

На Linux с FFmpeg, libx264 и ffprobe запустить из корня проекта. Путь вывода должен быть новым. Если убрать переменную DISPLAY_PROBE_MP4, файл не сохраняется.

```sh
DISPLAY_PROBE_MP4="$PWD/telemetry.mp4" cargo test --release --locked video_probe -- --ignored --nocapture
```

Тест использует 120 синтетических выборок, собирает PNG и отдельно передаёт RGBA из буфера Rust в FFmpeg. После перекодирования в H.264 извлекает Annex B без повторного сжатия. ffprobe проверяет число декодированных кадров, разрешение и кодек обоих файлов. В Windows EXE этого теста и FFmpeg нет.

## Проверка фонового видео без USB

Для Windows есть tests/background.py. Нужен Python 3 и собранный CJGUN-Video.exe. Тест создаёт изолированный временный профиль только для дочернего процесса, получает по 60 кадров с фонами MP4, «Сияние» и «Контур». Проверяет повторный выбор кодировщика из кэша. Выходная папка должна быть новой. Для аппаратного теста добавьте --gpu или укажите производителя через --vendor amd, --vendor intel либо --vendor nvidia. Пример с синтетическим источником и FFmpeg для проверки результата приведён ниже.

~~~sh
ffmpeg -f lavfi -i testsrc2=s=480x1920:r=24:d=0.8 -an -c:v libx264 -pix_fmt yuv420p sample.mp4
python tests/background.py CJGUN-Video.exe sample.mp4 output
ffprobe -v error -count_frames -show_entries stream=codec_name,width,height,nb_read_frames output/movie.h264
ffmpeg -v error -xerror -i output/aurora.h264 -f null -
ffmpeg -v error -xerror -i output/contour.h264 -f null -
~~~

## Диагностика видеокодировщиков Windows

Запуск сборки из корня проекта через `bash tools/build-probe.sh`. Утилита собирается в отдельном каталоге с флагом video-probe. Готовый файл при стандартном CARGO_TARGET_DIR находится в target/probe/CJGUN-Encoder-Probe.exe. Флаг меняет точку входа Windows на консольный тест. Не включайте его при сборке оконного приложения. Описание и файл запуска находятся в tools/encoder-probe.

Сравните `all` и `cpu` непосредственно в том сеансе Windows, в котором будет запускаться Display. Поиск через DXGI и MFTEnum2 учитывает адаптеры с разными драйверами. Для общих регистраций есть дополнительное перечисление MFTEnumEx. Утилита выбирает предварительный режим по серии кадров и не включает поток на реальной панели.

## Проверка на Intel в Linux

На машине с Intel на /dev/dri/renderD128, драйвером VA-API с кодированием H.264, FFmpeg и ffprobe выполните следующую команду.

~~~sh
cargo test --release --locked -- --ignored --exact video::intel_vaapi --nocapture
~~~

Тест проверяет PCI vendor, рисует «Магму» с «Контуром», преобразует кадры в NV12 общим кодом Display и передаёт их h264_vaapi. Проверяет декодирование всех 120 кадров без записи видео на диск. USB не открывается. Для проверки Windows нужен ПК с Intel и драйвером Media Foundation.

## Проверка гибридной графики в Windows

Запустите CJGUN-Video.exe gpu в рабочем сеансе Windows. Затем в Display выберите AMD, запустите вывод и сверьте название фактического кодировщика во вкладке USB. После остановки выберите «Авто» и проверьте повторно. Временное предпочтение GPU при ошибке запуска устанавливается родительским процессом Display или диагностикой gpu. Прямой вызов внутреннего --stream из тестов выполняется без этой логики.

## Alpha.12

Для сборки автономного HTML из constructor/ нужен Python 3. Полученный файл положите в архив как constructor/index.html. Встроены шрифт и его лицензия. Для генерации тестового пакета с двумя анимированными фонами нужны Node.js, Playwright Chromium и FFmpeg с libx264.

```sh
python3 tools/constructor.py editor.html
EDITOR=editor.html node tests/package.cjs checks/package
REUSE_MP4=1 python3 tests/site.py editor.html checks/package
target/release/cjgun-display --render checks/package/Spectrum.cjtheme checks/package/spectrum.png
target/release/cjgun-display --render checks/package/Vector.cjtheme checks/package/vector.png
target/release/cjgun-display --render checks/package/North-Flow.cjtheme checks/package/sample.png
```

Для проверки со сторонним шрифтом задайте TEST_FONT с путём к статическому TTF. По умолчанию используется Russo One из ui. Тест формирует отдельные файлы Spectrum.cjtheme, Vector.cjtheme, North-Flow.cjtheme. Файлы Sample.cjtheme и copy.cjtheme предназначены только для проверки. При наличии copy.cjtheme тест читает результат Windows и сверяет слои с исходным проектом.

Для отдельного тестового сайта достаточно собранного editor.html под именем index.html в отдельном каталоге. Встроены стили, шрифт, лицензия и скрипты. При раздаче нужен Content-Type text/html с UTF-8. Если сервер задаёт дополнительный CSP, проверьте совместимость со встроенными стилями и скриптами, загрузкой локальных Blob и шрифта. tests/site.py проверяет HTTP на временном порту loopback без публикации.

Для отдельного теста Windows используйте пустой временный профиль LOCALAPPDATA, содержащий CJGUN/Display/test-only и файл checks/package/Sample.cjtheme из предыдущего шага под именем CJGUN/Display/sample.cjtheme. Скопируйте tests.exe, CJGUN-Video.exe и WebView2Loader.dll рядом друг с другом. Запустите tests.exe --ignored package::tests::windows_bundle_preview --test-threads=1. Тест пишет только в изолированный профиль, вывод на USB не запускается. Не запускайте все игнорируемые тесты вместе, среди них есть проверка железа.

## Constructor Alpha.13

Новый конструктор выпускается отдельно. Windows-версия Display остаётся Alpha.12. Автономный HTML и страница для сайта идентичны. Нужна поддержка worker-src blob: в политике безопасности сайта. Скрипт tools/constructor.py включает field.js с обученными весами. Для обычной сборки HTML нужны только Python 3 и исходники, обучение не запускается.

```sh
python3 tools/constructor.py editor.html
EDITOR=editor.html node tests/package.cjs checks/package
EDITOR=editor.html node tests/generator.cjs checks/package
REUSE_MP4=1 python3 tests/site.py editor.html checks/package
node tests/benchmark-background.cjs
```

Эталонные веса можно заново получить командой OPENBLAS_NUM_THREADS=1 python3 tools/train_background.py с NumPy 2.2.6. Это перезапишет constructor/field.js. Фиксированный seed 413. Архитектура 3-24-24-2, 746 параметров. Два скрытых слоя с синусом. В проверочном прогоне на отдельной выборке из 4096 точек среднеквадратическая ошибка с извлечением корня снизилась с 0,760 до 0,135. Эта метрика относится к численным полям, художественное качество она не измеряет.

Тестовый архив содержит index.html, constructor/README.md в корне как README.md и две темы из проверок генератора. Для сайта достаточно index.html. Тест HTTP запускает обе серии проверок на loopback. Не загружайте на сайт файлы Sample.cjtheme из набора тестов.

## Display и Constructor Alpha.14

Сборщик tools/constructor.py включает общие файлы ui/gallery.js, ui/gallery.css и восемь архивов из themes в статическую страницу. Для проверки галереи используйте упакованный HTML. Исходная страница без сборки содержит только два создаваемых в браузере примера. В .zip для Windows положите проверенный editor.html под именем constructor/index.html, рядом constructor/README.md. В themes добавьте из проверок Vector.cjtheme, Spectrum.cjtheme, North-Flow.cjtheme, Ice.cjtheme и Mint.cjtheme.

После тестов пакета и генератора запустите проверку галереи. Тест HTTP запускает все три проверки подряд.

```sh
EDITOR=editor.html node tests/gallery.cjs checks/package
REUSE_MP4=1 python3 tests/site.py editor.html checks/package
```

В Windows каталог themes находится рядом с EXE. Программа принимает от интерфейса только числовой номер выбранной карточки и ориентацию. Файлы вне папки выбираются через системный диалог. Картинки формируются в памяти, установка в профиль выполняется только после явного выбора темы. Метки размера и даты изменения защищают от случайной замены файла во время просмотра. При тесте Windows windows_bundle_preview дополнительно проверяет обе ориентации видеофайла через галерею.
