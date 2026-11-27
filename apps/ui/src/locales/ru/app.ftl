# Russian (ru) translation. The IDs and placeholders must match en-US (ADR 0010).
# Plural forms follow the CLDR categories one, few, many and other.
# The form of address is formal (вы). Buttons are imperative verbs.

app-name = Betterm

## Боковая панель и список хостов

sidebar-label = Навигация
search-hosts-label = Поиск хостов
search-hosts-placeholder = Поиск хостов
hosts-heading = Хосты
hosts-group-ungrouped = Без группы
hosts-empty-title = Хостов пока нет.
hosts-no-match = Хостов по запросу «{ $query }» нет.
host-status-connected = Подключено
host-status-blocked = Заблокирован
host-status-offline = Не подключен
nav-keychain = Связка ключей
nav-known-hosts = Известные хосты
nav-settings = Настройки
tag-planned = Запланировано (M1)

## Действия

action-new-host = Добавить хост
action-new-tab = Открыть вкладку
action-close-tab = Закрыть вкладку
action-connect = Подключиться
action-reconnect = Переподключиться
action-remove-host = Удалить хост
action-cancel = Отменить
action-close = Закрыть
action-retry = Повторить
action-copy = Копировать
action-clear-search = Очистить поиск
action-trust-and-connect = Доверять и подключиться
action-save-host = Сохранить хост
action-keep-editing = Продолжить редактирование
action-discard-changes = Отбросить изменения

## Вкладки сеансов и строка состояния

tabs-label = Сеансы
tab-close-label = Закрыть { $host }
tab-new-output = Новый вывод
state-connecting = Подключение
state-connected = Подключено
state-closed = Отключено
state-error = Ошибка
state-blocked = Заблокировано
state-blocked-tab = Заблокировано: ключ хоста изменился
status-label = Состояние сеанса
status-no-session = Нет сеанса
status-session-time-label = Время сеанса

## Терминал

terminal-label = Терминал, { $host }
terminal-banner-connecting = Подключение к { $host }…
terminal-banner-closed = Удалённый хост закрыл соединение. Журнал прокрутки сохранён. Ввод отключён, пока вы не подключитесь снова.

## Пустой сеанс

empty-title = Сеанс не открыт.
empty-body = Выберите хост на боковой панели или нажмите Ctrl K, чтобы найти хосты и действия.

## Экраны, которые появятся в M1

planned-keychain-title = Связка ключей
planned-keychain-body = Ключи и учётные данные хранятся в зашифрованном хранилище. Хранилище появится в M1.
planned-known-hosts-title = Известные хосты
planned-known-hosts-body = Хост попадает в список при первой проверке его ключа. Список появится вместе с хранилищем в M1.
planned-settings-title = Настройки
planned-settings-body = Настройки сохраняются в хранилище, поэтому появятся в M1.
settings-language-stub = Выбор языка (Planned, M1)

## Проверка ключа хоста

host-key-title = Проверьте ключ хоста { $host }.
host-key-body = Betterm ещё не подключался к этому серверу. Сверьте отпечаток ниже с тем, который дал администратор сервера или консоль сервера.
host-key-label-host = Хост
host-key-label-fingerprint = Отпечаток (SHA256)
host-key-changed-title = Ключ хоста для { $host } изменился.
host-key-changed-body = Сервер предъявил ключ, который отличается от сохранённого для этого хоста. Причиной может быть переустановка сервера. Также это может означать, что соединение перехватывают. Betterm остановил соединение и не отправил учётные данные.
host-key-changed-label-presented = Предъявленный отпечаток
host-key-changed-close = Закрыть

## Новый хост

add-host-title = Новый хост
add-host-memory-note = Хосты хранятся в памяти на время этого сеанса. Пока они не сохраняются на диск.
field-name = Название
field-hostname = Адрес
field-hostname-hint = Имя хоста или IP-адрес
field-port = Порт
field-username = Имя пользователя
field-group = Группа
field-group-hint = Выберите группу или введите новую
field-tags = Метки
field-tags-hint = Нажмите Enter, чтобы добавить метку
tag-remove = Удалить метку { $tag }
field-auth = Способ входа
auth-password = Пароль
auth-key = Приватный ключ
field-password = Пароль
field-key = Текст приватного ключа
field-key-hint = Вставьте весь ключ, включая строки BEGIN и END.
field-passphrase = Парольная фраза к ключу (необязательно)
field-passphrase-hint = Оставьте поле пустым, если ключ не защищён парольной фразой.
error-name-required = Введите название этого хоста.
error-address-required = Введите имя хоста или IP-адрес.
error-port-range = Введите число от 1 до 65535.
error-username-required = Введите имя пользователя.
error-password-required = Введите пароль.
error-key-required = Вставьте текст приватного ключа.
error-key-format = Это не похоже на приватный ключ. Вставьте весь ключ, от строки BEGIN до строки END.
add-host-discard-title = Отбросить изменения?
add-host-discard-body = Хост, который вы заполняли, не сохранён.

## Удаление хоста

remove-host-title = Удалить хост { $host }?
remove-host-body = Betterm забудет этот хост и его сохранённые учётные данные. Открытые вкладки останутся подключёнными.

## Ошибки

error-auth-failed = Сервер отклонил сохранённые учётные данные для { $host }. Проверьте их и повторите попытку.
error-unreachable = Не удалось связаться с { $host }. Проверьте адрес и сеть, затем повторите попытку.
error-host-key-changed = Ключ хоста { $host } изменился. Betterm остановил соединение и не отправил учётные данные.
error-host-key-rejected = Ключ хоста { $host } отклонён. Betterm не отправил учётные данные.
error-session-closed = Сеанс закрыт.
error-not-found = Этого хоста больше нет.
error-invalid-input = Некоторые значения некорректны. Проверьте форму и повторите попытку.
error-not-implemented = Это действие недоступно в этой сборке.
error-unknown = Betterm не смог выполнить действие. Повторите попытку.

## Палитра команд

palette-label = Палитра команд
palette-placeholder = Поиск хостов и действий
palette-results-label = Результаты
palette-group-hosts = Хосты
palette-group-actions = Действия
palette-empty = По запросу «{ $query }» ничего не найдено.
palette-suggest-new-host = Новый хост «{ $query }»
palette-footer-move = Перейти
palette-footer-run = Выполнить
palette-footer-new-tab = Выполнить в новой вкладке
palette-footer-close = Закрыть

## Экран блокировки, синхронизация и смена кода (Planned, M1)

lock-title = Хранилище заблокировано
lock-password-label = Мастер-пароль
lock-unlock-button = Разблокировать

sync-pending-count = { $count ->
    [one] { NUMBER($count) } изменение ожидает синхронизации
    [few] { NUMBER($count) } изменения ожидают синхронизации
    [many] { NUMBER($count) } изменений ожидают синхронизации
   *[other] { NUMBER($count) } изменения ожидают синхронизации
}

rotation-help-text = Создаёт новый код восстановления и заново шифрует хранилище. Старые коды перестают работать. Копии старых шифротекстов, которые хранятся во внешнем сервисе или в резервной копии, остаются читаемыми старым ключом.

## Названия клавиш (подсказки палитры и меню)

key-enter = Enter
key-shift-enter = Shift Enter
key-escape = Esc
key-up = ↑
key-down = ↓

## Хосты, быстрое подключение, меню, заголовок терминала и строка состояния

hosts-toolbar-label = Действия с хостами
hosts-new-options-label = Другие способы добавить хост
host-more-label = Действия с хостом { $host }
action-import-hosts = Импортировать хосты
action-new-group = Новая группа
action-quick-connect = Быстрое подключение
action-copy-address = Копировать адрес
action-new-tab-menu = Варианты новой вкладки
tag-planned-m2 = Запланировано (M2)

quick-connect-title = Быстрое подключение
quick-connect-note = Быстрое подключение не сохраняет хост. Betterm создаёт временную запись для этого подключения и удаляет её, когда соединение установлено.
quick-connect-field = Адрес
quick-connect-hint = Формат: пользователь@хост или пользователь@хост:порт. Например, deploy@10.0.4.11.
quick-error-format = Введите адрес в виде пользователь@хост или пользователь@хост:порт.
quick-error-user = Введите имя пользователя перед знаком @.
quick-error-host = Введите имя хоста или IP-адрес после знака @. Адрес IPv6 заключите в квадратные скобки.
quick-error-port = Введите число от 1 до 65535 после двоеточия.

host-picker-title = Выберите хост
host-picker-body = Хост откроется в новой вкладке.
host-picker-empty = Хостов пока нет. Сначала добавьте хост, затем откройте его во вкладке.

term-search-label = Поиск в выводе
term-sftp-label = Панель SFTP
term-more-label = Другие действия
status-size = { $cols } × { $rows }
status-size-label = Размер терминала
status-encoding-label = Кодировка текста
status-latency-label = Задержка

sftp-placeholder-title = Панель SFTP
sftp-placeholder-body = Панель файлов появится в M2. Её сочетание клавиш показывает и скрывает это место.
