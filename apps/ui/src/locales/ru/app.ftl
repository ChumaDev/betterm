# Russian (ru) translation. The IDs and placeholders must match en-US (ADR 0010).
# Plural forms follow the CLDR categories one, few, many and other.

lock-title = Хранилище заблокировано
lock-password-label = Мастер-пароль
lock-unlock-button = Разблокировать

host-key-changed-title = Ключ хоста для { $host } изменился.
host-key-changed-body = Сервер предъявил другой ключ, чем тот, что был сохранён { $savedDate }. Причиной может быть переустановка сервера. Также это может означать, что соединение перехватывают. Betterm остановил соединение и не отправил учётные данные.
host-key-changed-close = Закрыть
host-key-changed-review = Открыть известные хосты

sync-pending-count = { $count ->
    [one] { NUMBER($count) } изменение ожидает синхронизации
    [few] { NUMBER($count) } изменения ожидают синхронизации
    [many] { NUMBER($count) } изменений ожидают синхронизации
   *[other] { NUMBER($count) } изменения ожидают синхронизации
}

rotation-help-text = Создаёт новый код восстановления и заново шифрует хранилище. Старые коды перестают работать. Копии старых шифротекстов, которые хранятся во внешнем сервисе или в резервной копии, остаются читаемыми старым ключом.

settings-language-stub = Выбор языка (Planned, M1)
