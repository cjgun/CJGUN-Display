# CJGUN Display. Компоненты и источники

Сборка для Windows x64 распространяется бесплатно для тестирования. Лицензии сторонних компонентов и уведомления об авторстве находятся в папке notices.

- Окно построено на Tao 0.30.8 и Wry 0.47.2. Модель окна, встроенных ресурсов и канала IPC следует архитектуре CJGUN Monitor. Разделение на рабочие режимы взято из подхода CJGUN Impulse LP. Из Monitor 1.0.0-alpha.17 перенесён модуль NVML и сокращён сборщик Win32.
- Фирменный знак CJGUN и часть сбора показателей Windows взяты из собственного CJGUN Monitor. Оформление следует Monitor и Impulse LP. Встроенные темы и коллекция из пяти статичных и пяти анимированных сцен созданы для CJGUN Display. Приложение использует Russo One, Jovanny Lemonad, SIL OFL 1.1. Шрифт и его уведомление взяты из комплекта собственных проектов. В архиве отсутствуют оригинальные темы, DLL, логотипы и прошивки производителя панели.
- Графика, видео и шрифты, которые пользователь добавляет в собственные темы, включаются в экспортируемый файл. Перед публикацией своей темы проверьте условия распространения этих материалов.
- USB реализован на Rust через nusb и системный WinUSB. Ориентир формата команд и статической константы совместимости src/turing-v1.bin - раздел Protocol notes MIT-проекта phstudy/turing-smart-screen-cli, ревизия d961aa4b4f6329b4c11ab7fc89236a9bffdb53b8. Уведомление включено в notices/cli-MIT.txt. Контрольный пакет tests/header-v1.dat сформирован отдельно для команды 101, метки времени 456789 и размера 102400, с заполнением PKCS7. Это тест сериализации, он не обращается к устройству.

https://github.com/phstudy/turing-smart-screen-cli/tree/d961aa4b4f6329b4c11ab7fc89236a9bffdb53b8

- В ходе исследования до проверки MIT-проекта читался драйвер turing-smart-screen-python 3.10.0 (GPL). Первоначальный тест сверял начало заголовка с ним, публичная константа первоначально получена из этого драйвера и повторно получена из описания MIT с проверкой совпадения. В процессе разработки также изучались сведения о слоях изображения и формате PNG в GPL-проекте Libre Panel v1.0.0. Их пакеты и исходные файлы в поставку не входят.

https://github.com/mathoudebine/turing-smart-screen-python/tree/3.10.0

https://github.com/syntensa/libre-panel/tree/v1.0.0

- Переписка на форуме подтверждает интерес к совместимости. Подтверждения лицензии на модификацию программы производителя не получено. Исполняемый файл производителя не использовался при сборке.

https://discuz.turzx.com/d/4162-turzx-updatevideo-protocol

- WebView2Loader.dll версии 1.0.2592.51 взят из webview2-com-sys 0.33.0 x64 и побайтово сверен с официальным NuGet Microsoft.Web.WebView2 этой версии. В notices находятся файлы LICENSE и NOTICE из NuGet, лицензия Rust-обёртки и тексты уведомлений библиотек. Для трёх webview2-com* без файла в архиве crate добавлен общий MIT из репозитория обёртки.
- This software is based in part on the work of the Independent JPEG Group. Отдельная выдержка лицензии IJG собрана из src/fdct.rs зависимости jpeg-encoder.
- В notices/inventory.txt указан граф зависимостей Rust для Windows GNU, включая сборочные. Это машинная опись.

## Совместимость и системные компоненты

Формат посылок Rev A и проверочные значения сверялись с открытым описанием протокола Bezel, основанным на документации и поведении turing-smart-screen-python.

https://github.com/slipalison/bezel/blob/main/docs/reverse-engineering/protocol-turing-rev-a.md

Декодирование MP4 выполняет системный Media Foundation Source Reader. Штатные темы и видео производителя в комплект не входят. «Сияние» рассчитывается в Rust. Дополнительные показания платы считываются у запущенного локального WMI-поставщика LibreHardwareMonitor, его двоичные файлы и драйверы в комплект не включены.

https://learn.microsoft.com/en-us/windows/win32/medfound/mf-source-reader-enable-video-processing

https://github.com/LibreHardwareMonitor/LibreHardwareMonitor
