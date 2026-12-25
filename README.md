# Atomic · интеграционная ветка

Ветка `atomic/integration-headless` предназначена для проверки изменений. Стабильный выпуск [821](https://github.com/RebelGun222/minecraft-for-rust/releases/tag/atomic-standalone-win-821) публикуется независимо. CI этой ветки не создаёт релизы. [Журнал](docs/atomic-integration-log.md) · [Что проверено](docs/atomic-coverage.json) · [Устройство ядра](docs/atomic-kernel-contract.md).

Для локальной проверки соберите лаунчер командой `cargo build --locked --release --manifest-path rebel-launcher/Cargo.toml`. Запустите `rebel-launcher/target/release/Atomic --atomic-verify` из терминала Linux. В Windows PowerShell используйте `Start-Process .\rebel-launcher\target\release\Atomic.exe -ArgumentList '--atomic-verify' -Wait -PassThru -RedirectStandardOutput replay.json`. Код выхода 0 и массив `reloaded_planks` со значениями 8 и 8 подтверждают проверку временного мира. Режим не запускает графику, механизм обновления или профиль.

## Запуск стабильного клиента

Сохраните **Atomic.exe** в отдельной папке с правом записи и каждый раз запускайте этот файл. Для старой сборки с другим именем сначала переименуйте файл в Atomic.exe. Открытый клиент лучше закрыть перед обновлением. Оставьте папку .atomic-standalone-updates на месте.

При запуске лаунчер проверяет последние 30 релизов RebelGun222/minecraft-for-rust через системный curl.exe. Принимаются обычные релизы с числовым тегом atomic-standalone-win-N и одним подходящим файлом Atomic.exe. Лаунчер отображает номер в заголовке и внизу окна. При отсутствии сети игра доступна. Кнопка «Проверить обновления» находится на главном экране.

После проверки размера, SHA-256 из GitHub и формата Windows x64 GUI лаунчер запускает выбранную версию. Если первый кадр не появился за 30 секунд, лаунчер возвращается к предыдущей версии. Проверка опирается на HTTPS и данные GitHub, отдельной цифровой подписи нет.

[Управление и сохранения](rebel-launcher/README.ru.md) · [Клиент](atomic-client/README.ru.md) · [Лицензия LGPL-3.0-or-later](LICENSE) · [Зависимости](THIRD-PARTY.txt) · [Лицензии шрифтов](rebel-launcher/assets/fonts/)

Сборка проекта требует Rust 1.99 или новее (проверено на 1.101.0) и Windows SDK или MinGW. При проверке совместимости CI задаёт ATOMIC_RELEASE_BUILD=821. Для последующих выпусков увеличивайте версию пакета, номер ATOMIC_RELEASE_BUILD и номер тега согласованно.

Играть → Одиночная игра → Выживание. Режим выбирается в игровом окне, не в лаунчере. [Новое меню и настройки](docs/atomic-menu-809.md) · [Каталог и непокрытые параметры](docs/stage1-catalog.md).

[Позиционная сетка верстака](docs/stage1-grid-812.md) · [Печь и выплавка железа в Руднике](docs/stage1-furnace-811.md) · [Автоподхват локального ресурспака и поддержанные ключи](docs/resource-packs-810.md).
