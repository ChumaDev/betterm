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
action-hide-sidebar = Скрыть боковую панель
action-show-sidebar = Показать боковую панель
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
planned-keychain-body = Ключи и учётные данные будут храниться в вашем зашифрованном хранилище. Этот раздел запланирован на M1 и пока ничего не делает.
settings-sync-title = Папка синхронизации
settings-sync-body = Betterm синхронизирует хранилище через папку, которую держит служба синхронизации: Syncthing, iCloud Drive или Dropbox. Каждое устройство задаёт свою папку. Путь хранится на этом устройстве и никогда не входит в хранилище.
sync-folder-label = Путь к папке
sync-folder-none = На этом устройстве папка синхронизации не задана.
sync-folder-read-failed = Betterm не смог прочитать сохранённую папку синхронизации.
sync-folder-save = Сохранить папку
sync-folder-saved = Папка синхронизации сохранена.
sync-now = Синхронизировать
sync-busy = Выполняется…
sync-result = Отправлено: { $sent }, получено: { $received }, отклонено: { $refused }, ждут родителя: { $waiting }.
sync-result-no-header = В папке пока нет заголовка, который может использовать это хранилище.
sync-auto-result = Автосинхронизация: отправлено: { $sent }, получено: { $received }, отклонено: { $refused }, ждут родителя: { $waiting }.
sync-auto-failed = Последняя автосинхронизация не завершилась. { $reason } Betterm повторит её сам.
sync-auto-none = Автосинхронизация ещё не работала. Она идёт, пока хранилище открыто и задана папка синхронизации.
sync-join-title = Присоединиться из папки
sync-join-body = На новом устройстве укажите папку синхронизации этого хранилища, его код восстановления и новый мастер-пароль. Затем нажмите «Синхронизировать сейчас» в настройках, чтобы получить записи.
sync-join-code = Код восстановления
sync-join-password = Новый мастер-пароль
sync-join-submit = Присоединить
sync-restore-title = Восстановить из папки
sync-restore-body = Используйте это на устройстве, где есть это хранилище, но нет мастер-пароля. Введите код восстановления и новый мастер-пароль. Записи сохранятся, сменится только пароль.
sync-restore-submit = Восстановить
sync-error-unreachable = Папка сейчас недоступна для чтения или записи. Ничего не изменилось.
sync-error-integrity = Данные в папке не соответствуют этому хранилищу. Ничего не применено.
sync-error-recovery-invalid = Код восстановления не открывает это хранилище.
sync-error-vault-exists = На этом устройстве уже есть хранилище, поэтому присоединения не было.
sync-error-vault-locked = Сначала разблокируйте хранилище.
sync-error-vault-absent = На этом устройстве ещё нет хранилища.
sync-error-invalid-input = Введите путь к папке.
sync-error-not-implemented = Присоединение из папки в этой сборке недоступно.
sync-error-unknown = Что-то пошло не так. Ничего не изменилось.
settings-language-title = Язык
settings-language-body = Betterm следует языку системы, если вы не выберете другой здесь. Выбор сохраняется на этом компьютере.
settings-language-label = Язык интерфейса
settings-language-system = Как в системе
language-name-en-us = English
language-name-ru = Русский

## Известные хосты (docs/DESIGN.md, разделы 5.13 и 5.8)

known-title = Известные хосты
known-intro = Betterm сохраняет каждый ключ хоста, которому вы доверились, с датой. Подключение, которое предъявляет другой ключ, заблокировано, пока вы не сбросите сохранённый ключ.
known-empty-title = Известных хостов пока нет
known-empty-body = Betterm сохранит здесь ключ хоста, когда вы впервые ему доверитесь.
known-col-host = Хост
known-col-fingerprint = Отпечаток
known-col-first-verified = Впервые подтверждён
known-col-last-used = Последнее подключение
known-col-status = Статус
known-status-current = Текущий
known-status-replaced = Заменён { $date }
known-copy-fingerprint = Копировать отпечаток
known-action-reset = Сбросить сохранённый ключ
known-action-remove = Удалить
known-action-reset-for = Сбросить сохранённый ключ для { $host }
known-action-remove-for = Удалить сохранённый ключ для { $host }
known-reset-title = Сбросить сохранённый ключ для { $host }?
known-reset-body = Ключ, сохранённый { $date }, останется в списке как заменённый. Следующее подключение к { $host } попросит проверить ключ, который предъявит сервер, и не отправит учётные данные до вашего решения.
known-reset-type = Введите { $host }, чтобы подтвердить.
known-reset-confirm = Сбросить сохранённый ключ
known-remove-title = Удалить сохранённый ключ для { $host }?
known-remove-body-current = Следующее подключение к { $host } попросит проверить ключ заново.
known-remove-body-replaced = Этот ключ заменён, поэтому ни одно подключение его не использует. Удаление только очищает историю.
known-remove-confirm = Удалить
known-gone = Этот сохранённый ключ уже не существует. Список обновлён.
known-load-failed = Не удалось загрузить сохранённые ключи. Попробуйте ещё раз.

## Проверка конфликтов (docs/DESIGN.md, раздел 5.14)

fork-banner-count = { $count ->
    [one] { NUMBER($count) } конфликт требует проверки
    [few] { NUMBER($count) } конфликта требуют проверки
    [many] { NUMBER($count) } конфликтов требуют проверки
   *[other] { NUMBER($count) } конфликта требуют проверки
}
action-review = Проверить
fork-title = Проверка конфликтов
fork-intro = Два устройства изменили эти элементы. Выберите версию, которую нужно сохранить. Каждая версия показана так, как она была сохранена, и ничего не объединяется.
fork-list-label = Конфликты
fork-item = { $kind }: конфликт { $index }
fork-version = Версия { $index }
fork-field-secret = сохранено, не показано
fork-deleted = Эта версия удаляет элемент.
fork-use = Использовать эту версию
fork-loading = Загрузка…
fork-empty = Конфликтов для проверки нет.
fork-load-failed = Не удалось загрузить конфликты. Попробуйте ещё раз.
fork-kind-group = Группа
fork-kind-host = Хост
fork-kind-identity = Учётная запись
fork-kind-ssh-key = SSH-ключ
fork-kind-snippet = Фрагмент
fork-kind-known-host = Известный хост
fork-kind-port-forward = Проброс порта
fork-kind-setting = Настройка
fork-kind-other = Элемент
fork-delete-title = Удалить { $item }?
fork-delete-body = Элемент будет удалён. Каждая версия сохранится в его истории.
fork-field-name = Название
fork-field-hostname = Адрес
fork-field-port = Порт
fork-field-tags = Метки
fork-field-username = Имя пользователя
fork-field-group = Группа
fork-field-key = Ключ
fork-field-auth = Способ входа
fork-field-label = Метка
fork-field-ssh-key = SSH-ключ
fork-field-password = Пароль
fork-field-pem = Приватный ключ
fork-field-passphrase = Парольная фраза
fork-field-body = Содержимое
fork-field-algorithm = Алгоритм
fork-field-public-key = Открытый ключ
fork-field-fingerprint = Отпечаток
fork-field-first-seen = Впервые подтверждён
fork-field-last-verified = Последняя проверка
fork-field-replaced-at = Заменён
fork-field-host = Хост
fork-field-kind = Тип
fork-field-bind-address = Адрес привязки
fork-field-bind-port = Порт привязки
fork-field-target-host = Целевой хост
fork-field-target-port = Целевой порт
fork-field-value = Значение
fork-auth-prompt = Запрос при входе
fork-auth-agent = Агент SSH
fork-auth-password = Пароль
fork-auth-key = Приватный ключ
fork-forward-local = Локальный
fork-forward-remote = Удалённый
error-fork-changed = Версии изменились, пока вы их проверяли. Ничего не изменено. Проверьте текущие версии и выберите снова.

## Проверка ключа хоста

host-key-title = Проверьте ключ хоста { $host }.
host-key-body = Betterm ещё не подключался к этому серверу. Сверьте отпечаток ниже с тем, который дал администратор сервера или консоль сервера.
host-key-label-host = Хост
host-key-label-fingerprint = Отпечаток (SHA256)
host-key-changed-title = Ключ хоста для { $host } изменился.
host-key-changed-body = Сервер предъявил ключ, который отличается от сохранённого для этого хоста. Причиной может быть переустановка сервера. Также это может означать, что соединение перехватывают. Betterm остановил соединение и не отправил учётные данные.
host-key-changed-label-presented = Предъявленный отпечаток
host-key-changed-review = Проверить сохранённый ключ
host-key-changed-close = Закрыть

## Новый хост

add-host-title = Новый хост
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
action-new-group = Новая группа
action-quick-connect = Быстрое подключение
action-copy-address = Копировать адрес
action-new-tab-menu = Варианты новой вкладки
tag-planned-m2 = Запланировано (M2)

quick-connect-title = Быстрое подключение
quick-connect-note = Быстрое подключение не сохраняет хост. Betterm держит адрес и введённый пароль в памяти только для этого подключения и забывает их, когда соединение установлено или не удалось.
quick-connect-field = Адрес
quick-connect-hint = Формат: пользователь@хост или пользователь@хост:порт. Например, deploy@10.0.4.11.
quick-connect-password = Пароль (необязательно)
quick-connect-password-hint = Оставьте пустым, чтобы подключиться без пароля. Вход по ключу в быстром подключении недоступен.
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

## Метки хостов и фильтр по меткам

tags-filter-label = Фильтр хостов по метке
tag-filter-clear = Сбросить фильтр по метке
hosts-no-tag-match = Нет хостов с меткой «{ $tag }».

## Изменение хоста

action-edit-host = Изменить хост
edit-host-title = Изменить хост
edit-host-discard-body = Изменения этого хоста не сохранены.
field-password-keep = Оставить сохранённый пароль
field-key-keep = Оставить сохранённый ключ

## Импорт из конфигурации OpenSSH

action-import-ssh-config = Импорт из конфигурации SSH
import-result-title = Импорт из конфигурации SSH
import-added = { $count ->
    [one] Добавлен { NUMBER($count) } хост.
    [few] Добавлено { NUMBER($count) } хоста.
    [many] Добавлено { NUMBER($count) } хостов.
   *[other] Добавлено { NUMBER($count) } хоста.
}
import-none = Новых хостов не добавлено.
import-skipped-heading = Пропущенные записи
skip-no-hostname = В записи не указано имя хоста.
skip-passphrase-protected-key = Ключ защищён парольной фразой. Добавьте этот хост вручную.
skip-key-unreadable = Файл ключа не удаётся прочитать.
skip-include-not-supported = Директивы Include пока не поддерживаются.
skip-match-not-supported = Блоки Match пока не поддерживаются.
skip-unknown = Запись пропущена.

## Панель SFTP

sftp-title = Файлы
sftp-panel-label = Панель SFTP для { $host }
sftp-breadcrumb-label = Путь к папке
sftp-files-label = Файлы в этой папке
sftp-opening = Открываем файловое соединение…
sftp-loading = Загружаем папку…
sftp-empty = Эта папка пуста.
sftp-open-folder-hint = Дважды щёлкните, чтобы открыть
sftp-parent = Родительская папка
sftp-action-new-folder = Новая папка
sftp-action-upload = Загрузить
sftp-upload-dialog-title = Выберите файл для загрузки
sftp-download-dialog-title = Сохранить файл как
sftp-row-download = Скачать
sftp-row-rename = Переименовать
sftp-row-delete = Удалить
sftp-new-folder-title = Новая папка
sftp-rename-title = Переименовать { $name }
sftp-name-label = Имя
sftp-name-required = Введите имя.
sftp-delete-title = Удалить { $name }?
sftp-delete-folder-body = Удалить можно только пустую папку. Сначала удалите её содержимое. Отменить это нельзя.
sftp-delete-file-body = Файл будет удалён с сервера. Отменить это нельзя.
sftp-unavailable = Панели файлов нужен сохранённый хост.
action-create-folder = Создать папку
action-rename = Переименовать
action-delete = Удалить
action-refresh = Обновить

## Сбои SFTP. Текст не называет файл, потому что детали в контракте всегда пустые.

error-sftp-failed = Операция с файлом не завершилась на сервере. Проверьте папку и повторите попытку.
error-sftp-folder-not-removed = Папку не удалось удалить. Удалить можно только пустую папку: очистите её и повторите попытку.
error-path-exists = Здесь уже есть элемент с таким именем. Выберите другое имя.
error-permission-denied = Сервер не разрешает это действие для вашей учётной записи. Выберите другую папку.
error-sftp-closed = Файловое соединение закрыто. Откройте панель снова, чтобы подключиться.
error-invalid-path = Это имя или путь недопустимы. Уберите косую черту из имени и повторите попытку.

## Хранилище: создание, разблокировка, восстановление и блокировка (docs/DESIGN.md, разделы 5.2–5.4)
## Текст прямо говорит, что мастер-пароль и код восстановления — единственный способ вернуться в хранилище.

create-title = Создание хранилища
create-intro = Мастер-пароль и код восстановления — единственный способ вернуться в это хранилище. Betterm не может сбросить ни один из них за вас.
vault-password-label = Мастер-пароль
vault-password-hint = Не менее 12 знаков.
vault-confirm-label = Повторите мастер-пароль
action-create-vault = Создать хранилище
action-creating-vault = Создание хранилища…
recovery-title = Сохраните код восстановления
recovery-intro = Betterm показывает этот код один раз и не хранит его копию. Вместе с мастер-паролем он — единственный способ вернуться в это хранилище. Сохраните его в надёжном месте, прежде чем продолжить.
recovery-code-label = Код восстановления
recovery-copied = Код восстановления скопирован.
recovery-copy-failed = Не удалось скопировать код. Выделите его и скопируйте вручную.
recovery-stored-label = Код восстановления сохранён
recovery-stored-required = Подтвердите, что код восстановления сохранён, прежде чем продолжить.
action-continue = Продолжить
unlock-intro = Введите мастер-пароль, чтобы разблокировать хранилище.
action-unlocking = Разблокировка…
action-restore-with-code = Восстановить с кодом восстановления
restore-title = Восстановление с кодом восстановления
restore-intro = Введите код восстановления, который вы получили при создании хранилища, и выберите новый мастер-пароль. Код восстановления не меняется.
recovery-code-hint = Дефисы и пробелы можно не вводить.
restore-password-label = Новый мастер-пароль
restore-confirm-label = Повторите новый мастер-пароль
action-restore-vault = Восстановить хранилище
action-restoring = Восстановление…
action-back-to-unlock = Назад к разблокировке
action-restore-from-folder = Восстановить из папки синхронизации
action-back = Назад
action-join-existing-vault = Подключиться к существующему хранилищу
action-joining = Подключение…
join-folder-label = Папка синхронизации
join-folder-hint = Полный путь к папке, в которой лежит это хранилище, на этом компьютере.
join-folder-required = Укажите путь к папке синхронизации.
action-lock-vault = Заблокировать хранилище
error-password-too-short = Для мастер-пароля используйте не менее 12 знаков.
error-password-mismatch = Пароли не совпадают.
error-master-password-required = Введите мастер-пароль.
error-recovery-code-required = Введите код восстановления.
error-recovery-code-typing = В коде восстановления опечатка. Проверьте каждую группу.
error-vault-locked = Хранилище заблокировано. Разблокируйте его, чтобы продолжить.
error-vault-absent = Хранилище ещё не создано. Создайте его, чтобы продолжить.
error-vault-exists = Хранилище уже существует. Разблокируйте его.
error-vault-busy = Это хранилище уже открыто в другом окне Betterm. Закройте его там и попробуйте снова. Ничего не изменено.
error-wrong-password = Не удалось разблокировать с этим паролем.
error-recovery-invalid = Этот код восстановления не совпадает с этим хранилищем.
error-vault-integrity = Betterm не смог проверить хранилище, поэтому не открыл его. Ничего не изменено. Проверьте папку хранилища и повторите попытку.
error-vault-fork = Две версии этого элемента различаются. Betterm сохранил обе и ничего не изменил. Проверьте конфликты, чтобы выбрать одну.
error-vault-io = Betterm не смог прочитать или записать хранилище. Проверьте, что его папка доступна, и повторите попытку.
