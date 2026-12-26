# Atomic Preview · сверка работающих семейств с Java 26.4 final

Снимок аудита: **26.12.2026, 20:32 UTC**, исходное дерево
[117e5776](https://github.com/RebelGun222/minecraft-for-rust/commit/117e577668ef30a611111f24a1ca85a55bac0e93).
Цель — Java **26.4 final**, не 26.3 и не 26.4.1. Это карта функций текущего
превью, а не план реализации и не сертификация совместимости.

**[Машиночитаемая матрица: 69 отдельных утверждений](gameplay-runtime264.tsv).**
В каждой строке: область, источник ожидания, ожидаемая функция, фактический
статус Atomic, свидетельство/коммит/ОС, отдельная единица и граница проверки.
Строки и знаменатели НЕ складываются в процент паритета.

## Что проверено на самом кандидате

[RC117E, полный SHA 117e577668ef30a611111f24a1ca85a55bac0e93](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52002515907)
— частично зелёный нативный прогон, **не готовая сборка**. Проверка статусов
GitHub jobs на момент снимка:

| Проверка | Windows 2025 | Ubuntu 24.04 |
|---|---|---|
| Rust: raw chunk / ordinary gameplay & legacy saves / launcher contracts | прошли | прошли |
| Menu + source contract / ordinary container control receipts | прошли (65 кадров/529 наблюдений) | ожидается |
| Drop-clock: 6000 реальных тиков, два переоткрытия | прошёл | прошёл |
| Native pointer capture/release/focus edge | прошёл | отдельная Windows-проверка |
| Classic base/raised skin & F5 | прошёл | прошёл |
| Ordinary natural food | прошёл | прошёл |
| Air: natural lake, damage, shore | в процессе | **не прошёл** |
| Death & respawn | ожидается | прошёл |
| Armor | ожидается | в процессе |
| Baseline ordinary native route | ожидается | ожидается |

На Linux Air доказаны пустые пузырьки и три действительных кадра после
урона (17/15/13 половинок сердца); ранний кадр 19 был до первого утопления.
Ошибка диагностического сопоставления снимка с HP после дорогостоящего
анализа. Исправление
[AIR_FIX, 810559fd4f987e15a915e1c1ba96a9337d26d9b8](https://github.com/RebelGun222/minecraft-for-rust/commit/810559fd4f987e15a915e1c1ba96a9337d26d9b8)
(локальный изолированный 110aaeed): четыре настоящих кадра перепроверены,
сухой/частичный/устаревший кадры отклоняются, 30/30 Rust тестов прошли.
**Нативный повтор исправления ещё не подтверждён.** Сам маршрут до сухой опоры
в этом неудачном Linux прогоне не завершён.

Отдельные более ранние, не подменяющие RC свидетельства:

* **R606A** — 606a0ed4, Windows и Linux нативные обычные menus зелёные.
  Независимая RU сверка объединённых Survival/Creative receipts 40/49
  совпадений, 0 расхождений, 9 не наблюдались. Это только выбранные языковые
  строки, не измерение полной компоновки.
* **R_A7** — [a7be478f5aac9f52b06b471829aeca7985e97ad7](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52001239777),
  Windows food и armor независимо зелёные до нового полного прогона.
* [Исторический Linux Air/shore](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/51988131128)
  — индивидуальный outcome успеха: частичный воздух, HP от реального урона,
  выход на сухую опору, refill 300. Не считать текущим RC.

Сценарии работают в одноразовых чистых профилях, через обычные ОС-ввод,
Play → игровой экран. Нативная Mesa в CI не описывает производительность
пользовательского компьютера; нет подтверждения на его GPU.
Гейт [workflow](../../.github/workflows/atomic-survival-loop.yml) не заменяет
реальную установку или разрешение на распространение. Новый EXE, GitHub Release
и stable channel здесь не менялись.

## Главное различие между данными и игрой

Реестры 1686 предметов / 1311 блоков / 37840 состояний / 163 типа сущностей
проверены как справочники. Из 2107 рецептов 1206 обычных форм сетки исполняются
в проверенном домене, 498 станционных записей — отдельные планы; из них 107
относятся к трём подключённым тепловым станциям. 403 специальных или
компонентных рецепта остаются за пределом. 1420 лут-таблиц совпадают по структуре,
1101/1226 блоковых таблиц имеют проверенный вычислитель V1+V2, но не столько
доступных в игре блоков. В ordinary допущены 66/99 reviewed shared cubes и 14/19
рудных идентичностей; наличие ингредиентов в живой игре требует отдельного
доказательства. 172/1686 зарегистрированных ID имеют штатное изображение или
модель, не обязательно естественно достижимый предмет.

**Что реально есть:** два обычных режима с собственным ограниченным генератором
128×128×256, рельеф/деревья/вода/пещеры, сохранение Seed+edits+pose, базовая
добыча/инвентарь/крафт/печи, голод/восстановление/еда, экипировка 4 слотов,
дыхание/утопление, одиночная смерть/явный respawn, задержка и срок жизни
дропа, 18 переназначаемых действий, F5, собственная классическая модель с
raised skins и готовыми Rust pose ветвями, реальные меню и локальные настройки.

**Что остаётся:** полный Java generator/chunk streaming/dimensions/structures,
течение и плавание, мобы/AI/обычный бой, эффекты и зачарования, offhand, все
позы/клавиатурные контейнеры/книга рецептов, остальные станции и предметы,
полный Creative, Hardcore/Adventure/Spectator, live world rules, LAN/servers/
Realms/Friends, совместимость Java Anvil/network и полное соответствие UI.
Отсутствующие возможности не превращаются в рабочие только от наличия таблицы,
иконки или подписи.

## Источники и уровни свидетельств

Сокращения в TSV:

| Код | Закреплённое происхождение |
|---|---|
| O26 | [Minecraft Java Edition 26.4, официально 8.12.2026](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-4) |
| O23 | [26.3, 15.09.2026](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-3) — World Options/input |
| O22 | [26.2, 16.06.2026](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-2) — Friends, не P2P final |
| O19 | [1.19.4 official, historical](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-19-4) — Create World tabs, не свидетельство всей 26.4 |
| O_BASIC | [Официальное базовое управление](https://www.minecraft.net/en-us/article/minecraft-controls), [How to Minecraft](https://www.minecraft.net/en-us/article/how-minecraft), не полная версия-сверка |
| DATA | [Minestom 26.4-rv1](https://github.com/Minestom/MinestomData), [go-mclib/data 3705082273ae2c6c46db30e988ea5bdc12ff88f4](https://github.com/go-mclib/data/tree/3705082273ae2c6c46db30e988ea5bdc12ff88f4), [mcmeta loot 7161196877ca83314bf2ebf209f4def73fe0456f](https://github.com/misode/mcmeta/tree/7161196877ca83314bf2ebf209f4def73fe0456f), [components 88c34457d51e355d4539d2aec79e4ba508cda173](https://github.com/misode/mcmeta/tree/88c34457d51e355d4539d2aec79e4ba508cda173); точные хеши и сравнения в указанном документе строки |
| VXL_WORLD | [jtbirdsell/voxelcraft 4ac206015d13bf7475ecbd3648a648ca767d7bae](https://github.com/jtbirdsell/voxelcraft/tree/4ac206015d13bf7475ecbd3648a648ca767d7bae), MIT; worldgen, armor transfer, death (лицензия и pinned files в third_party/atomic-voxelgen) |
| VXL_THERMAL | [BrendanH18/VoxelCraft af4618ba05e64ba59d168053767733027af32488, furnace.rs](https://github.com/BrendanH18/VoxelCraft/blob/af4618ba05e64ba59d168053767733027af32488/src/world/furnace.rs), MIT; тепловые транзакции, не старые игровые данные |
| VXL_MOTION | [BrendanH18/VoxelCraft, тот же exact pin](https://github.com/BrendanH18/VoxelCraft/tree/af4618ba05e64ba59d168053767733027af32488), MIT option, player model/pose source |
| RC_MOTION | [Rustcraft df6fcaf9f8bcbece87a9753be82a955343674b46](https://github.com/neotoxicfr/rustcraft/tree/df6fcaf9f8bcbece87a9753be82a955343674b46), MIT option |
| H_MIT | [Horizon 59dff1a36bb3a2308f120480e57a2e01c4ba1aae](https://github.com/horizon-rust/horizon/tree/59dff1a36bb3a2308f120480e57a2e01c4ba1aae), MIT pre-relicense; [food/combat/eat provenance](../../third_party/horizon-vitals/ORIGIN.md), [air provenance](../../third_party/horizon-vitals/AIR-ORIGIN.md) |
| H26, H26_UI | [Horizon final 26.4 fdbb47cf967baeb810516332a19c79716f27cc39](https://github.com/horizon-rust/horizon/tree/fdbb47cf967baeb810516332a19c79716f27cc39), независимая сверка/geometry model, **не** источник вставки нового кода или proof Java |
| LANG26 | [Три verified immutable Mojang JSON](../menus/locale-provenance264.md); точные RU ключи, не геометрия |
| ATELIER | [Собственные Atlas и mapping](../visual-26.4/README.md), [nature](../visual-26.4/atelier-nature.md), [item coverage](../visual-26.4/item-coverage.tsv) — нет protected art |
| ATOMIC_NATIVE | Независимый baseline/сценарий Atomic, не внешний оригинальный источник |

data_verified/default_data_verified — согласие фактов или справочника;
source_headless — рабочий Rust в заявленном проверенном домене;
native_pass — конкретный реальный OS-сценарий зелёный, не вся механика;
native_partial — ограниченный сценарий/предыдущий зелёный/ожидание RC;
native_partial_red — отдельный настоящий провал текущего кандидата;
source_headless_and_historical/source_headless_and_native_partial
уточняют смешанное свидетельство; not_implemented/not_verified —
отсутствующий runtime или неподтверждённый результат.

Документы предыдущих пакетов фиксируют границы *того* этапа (например, до
еды/экипировки/возрождения); актуальные строки выше отмечают более позднее
подключение явно. Нет ни одного сертифицированного парного прогона самой
Java 26.4. Инструменты [paired-observations264](../../tools/paired-observations264/README.md)
строго отделяют expected-from-data, atomic-observed и java-observed;
наличие тестовых fixtures не означает настоящих Java запусков.

**Обновление после снимка (20:37 UTC).** На RC117E прошли также Windows Air, Windows Death, Linux Armor и Linux Baseline. Перепроверка нового кандидата [5fd65151, обе ОС](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52005027742) и [его отдельные экраны RU](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52005027638) запущены; ссылка на запуск не означает, что он прошёл.
