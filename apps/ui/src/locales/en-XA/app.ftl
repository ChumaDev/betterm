# Pseudolocale generated from src/locales/en-US/app.ftl by scripts/pseudolocalize.mjs. Do not edit by hand.

# UI strings for Betterm. en-US is the source of truth (ADR 0010).
# Message IDs are lowercase with hyphens. An attribute is written as id.attribute.
# Every ID must exist in ru with the same placeholders.
# Placeholders: { $host } is a host's display name. Addresses and fingerprints are data and are not in this file.

app-name = [Ƀéţţéŗɱ~~~]

## Sidebar and host list (docs/DESIGN.md sections 3 and 5.1)

sidebar-label = [Ñàṽïĝàţïöñ~~~]
search-hosts-label = [Šéàŗçĥ ĥöšţš~~~~]
search-hosts-placeholder = [Šéàŗçĥ ĥöšţš~~~~]
hosts-heading = [Ĥöšţš~~]
hosts-group-ungrouped = [Üñĝŗöüþéđ~~~]
hosts-empty-title = [Ñö ĥöšţš ÿéţ.~~~]
hosts-no-match = [Ñö ĥöšţš ɱàţçĥ "~~~~{ $query }".]
host-status-connected = [Çöññéçţéđ~~~]
host-status-blocked = [Ƀļöçķéđ~~~]
host-status-offline = [Ñöţ çöññéçţéđ~~~~]
nav-keychain = [Ķéÿçĥàïñ~~~]
nav-known-hosts = [Ķñöŵñ ĥöšţš~~~]
nav-settings = [Šéţţïñĝš~~~]
tag-planned = [Þļàññéđ (Ɱ1)~~~]

## Actions

action-new-host = [Ñéŵ ĥöšţ~~~]
action-new-tab = [Ñéŵ ţàƀ~~]
action-close-tab = [Çļöšé ţàƀ~~~]
action-connect = [Çöññéçţ~~~]
action-reconnect = [Ŗéçöññéçţ~~~]
action-remove-host = [Ŗéɱöṽé ĥöšţ~~~]
action-cancel = [Çàñçéļ~~]
action-close = [Çļöšé~~]
action-retry = [Ŗéţŗÿ~~]
action-copy = [Çöþÿ~~]
action-clear-search = [Çļéàŗ šéàŗçĥ~~~~]
action-trust-and-connect = [Ţŗüšţ àñđ çöññéçţ~~~~~]
action-save-host = [Šàṽé ĥöšţ~~~]
action-keep-editing = [Ķééþ éđïţïñĝ~~~~]
action-discard-changes = [Đïšçàŗđ çĥàñĝéš~~~~~]

## Session tabs and status bar (docs/DESIGN.md sections 5.9 and 4)

tabs-label = [Šéššïöñš~~~]
tab-close-label = [Çļöšé ~~{ $host }]
tab-new-output = [Ñéŵ öüţþüţ~~~]
state-connecting = [Çöññéçţïñĝ~~~]
state-connected = [Çöññéçţéđ~~~]
state-closed = [Đïšçöññéçţéđ~~~~]
state-error = [Ƒàïļéđ~~]
state-blocked = [Ƀļöçķéđ~~~]
state-blocked-tab = [Ƀļöçķéđ: ĥöšţ ķéÿ çĥàñĝéđ~~~~~~~]
status-label = [Šéššïöñ šţàţüš~~~~]
status-no-session = [Ñö šéššïöñ~~~]
status-session-time-label = [Šéššïöñ ţïɱé~~~~]

## Terminal (docs/DESIGN.md sections 5.9 and 4)

terminal-label = [Ţéŗɱïñàļ, ~~~{ $host }]
terminal-banner-connecting = [Çöññéçţïñĝ ţö ~~~~{ $host }…]
terminal-banner-closed = [Ţĥé ŗéɱöţé ĥöšţ çļöšéđ ţĥé çöññéçţïöñ. Šçŗöļļƀàçķ ïš ķéþţ. Ïñþüţ šţàÿš öƒƒ üñţïļ ÿöü ŗéçöññéçţ.~~~~~~~~~~~~~~~~~~~~~~~~]

## Empty session (docs/DESIGN.md section 5.1)

empty-title = [Ñö šéššïöñ öþéñ.~~~~]
empty-body = [Þïçķ à ĥöšţ ïñ ţĥé šïđéƀàŗ, öŗ þŗéšš Çţŗļ Ķ ţö šéàŗçĥ ĥöšţš àñđ àçţïöñš.~~~~~~~~~~~~~~~~~]

## Planned screens (docs/DESIGN.md sections 5.13 and 5.15)

planned-keychain-title = [Ķéÿçĥàïñ~~~]
planned-keychain-body = [Ķéÿš àñđ ïđéñţïţïéš àŗé šţöŗéđ ïñ ţĥé éñçŗÿþţéđ ṽàüļţ. Ţĥé ṽàüļţ àŗŗïṽéš ïñ Ɱ1.~~~~~~~~~~~~~~~~~~~]
planned-known-hosts-title = [Ķñöŵñ ĥöšţš~~~]
planned-known-hosts-body = [Ĥöšţš àŗé àđđéđ ţĥé ƒïŗšţ ţïɱé ÿöü ṽéŗïƒÿ ţĥéɱ. Ţĥé ļïšţ àŗŗïṽéš ŵïţĥ ţĥé ṽàüļţ ïñ Ɱ1.~~~~~~~~~~~~~~~~~~~~~]
planned-settings-title = [Šéţţïñĝš~~~]
planned-settings-body = [Šéţţïñĝš àŗé šàṽéđ ŵïţĥ ţĥé ṽàüļţ, šö ţĥéÿ àŗŗïṽé ïñ Ɱ1.~~~~~~~~~~~~~]
settings-language-stub = [Ļàñĝüàĝé öṽéŗŗïđé (Þļàññéđ, Ɱ1)~~~~~~~~]

## Host-key verification (docs/DESIGN.md sections 5.7 and 5.8)

host-key-title = [Ṽéŗïƒÿ ţĥé ĥöšţ ķéÿ ƒöŗ ~~~~~~{ $host }.]
host-key-body = [Ƀéţţéŗɱ ĥàš ñöţ çöññéçţéđ ţö ţĥïš šéŗṽéŗ ƀéƒöŗé. Çöɱþàŗé ţĥé ƒïñĝéŗþŗïñţ ƀéļöŵ ŵïţĥ ţĥé öñé ƒŗöɱ ÿöüŗ šéŗṽéŗ àđɱïñïšţŗàţöŗ öŗ ţĥé šéŗṽéŗ çöñšöļé.~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~]
host-key-label-host = [Ĥöšţ~~]
host-key-label-fingerprint = [Ƒïñĝéŗþŗïñţ (ŠĤÀ256)~~~~~]
host-key-changed-title = [Ĥöšţ ķéÿ çĥàñĝéđ ƒöŗ ~~~~~~{ $host }.]
host-key-changed-body = [Ţĥé šéŗṽéŗ þŗéšéñţéđ à đïƒƒéŗéñţ ķéÿ ţĥàñ ţĥé öñé Ƀéţţéŗɱ šàṽéđ ƒöŗ ţĥïš ĥöšţ. À ŗéïñšţàļļ çàñ çàüšé ţĥïš. Ïţ çàñ àļšö ɱéàñ ţĥé çöññéçţïöñ ïš ƀéïñĝ ïñţéŗçéþţéđ. Ƀéţţéŗɱ šţöþþéđ ţĥé çöññéçţïöñ àñđ šéñţ ñö çŗéđéñţïàļš.~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~]
host-key-changed-label-presented = [Þŗéšéñţéđ ƒïñĝéŗþŗïñţ~~~~~~]
host-key-changed-close = [Çļöšé~~]

## Add host (docs/DESIGN.md section 5.5)

add-host-title = [Ñéŵ ĥöšţ~~~]
add-host-memory-note = [Ĥöšţš àŗé ķéþţ ïñ ɱéɱöŗÿ ƒöŗ ţĥïš šéššïöñ. Ţĥéÿ àŗé ñöţ šàṽéđ ţö đïšķ ÿéţ.~~~~~~~~~~~~~~~~~~]
field-name = [Ļàƀéļ~~]
field-hostname = [Àđđŗéšš~~~]
field-hostname-hint = [Ĥöšţ ñàɱé öŗ ÏÞ àđđŗéšš~~~~~~]
field-port = [Þöŗţ~~]
field-username = [Üšéŗñàɱé~~~]
field-group = [Ĝŗöüþ~~]
field-group-hint = [Çĥööšé à ĝŗöüþ öŗ ţÿþé à ñéŵ öñé~~~~~~~~]
field-tags = [Ţàĝš~~]
field-tags-hint = [Þŗéšš Éñţéŗ ţö àđđ à ţàĝ~~~~~~]
tag-remove = [Ŗéɱöṽé ţàĝ ~~~{ $tag }]
field-auth = [Àüţĥéñţïçàţïöñ~~~~~]
auth-password = [Þàššŵöŗđ~~~]
auth-key = [Þŗïṽàţé ķéÿ~~~]
field-password = [Þàššŵöŗđ~~~]
field-key = [Þŗïṽàţé ķéÿ ţéẋţ~~~~~]
field-key-hint = [Þàšţé ţĥé ŵĥöļé ķéÿ, ïñçļüđïñĝ ţĥé ɃÉĜÏÑ àñđ ÉÑĐ ļïñéš.~~~~~~~~~~~~~~]
field-passphrase = [Ķéÿ þàššþĥŗàšé (öþţïöñàļ)~~~~~~~]
field-passphrase-hint = [Ļéàṽé éɱþţÿ ƒöŗ à ķéÿ ŵïţĥöüţ à þàššþĥŗàšé.~~~~~~~~~~~]
error-name-required = [Éñţéŗ à ļàƀéļ ƒöŗ ţĥïš ĥöšţ.~~~~~~~]
error-address-required = [Éñţéŗ à ĥöšţ ñàɱé öŗ àñ ÏÞ àđđŗéšš.~~~~~~~~~]
error-port-range = [Üšé à ñüɱƀéŗ ƒŗöɱ 1 ţö 65535.~~~~~]
error-username-required = [Éñţéŗ à üšéŗñàɱé.~~~~~]
error-password-required = [Éñţéŗ à þàššŵöŗđ.~~~~~]
error-key-required = [Þàšţé ţĥé þŗïṽàţé ķéÿ ţéẋţ.~~~~~~~]
error-key-format = [Ţĥïš đöéš ñöţ ļööķ ļïķé à þŗïṽàţé ķéÿ. Þàšţé ţĥé ŵĥöļé ķéÿ, ƒŗöɱ ţĥé ɃÉĜÏÑ ļïñé ţö ţĥé ÉÑĐ ļïñé.~~~~~~~~~~~~~~~~~~~~~~~]
add-host-discard-title = [Đïšçàŗđ çĥàñĝéš?~~~~~]
add-host-discard-body = [Ţĥé ĥöšţ ÿöü ŵéŗé éñţéŗïñĝ ïš ñöţ šàṽéđ.~~~~~~~~~~]

## Remove host (docs/DESIGN.md section 5.13)

remove-host-title = [Ŗéɱöṽé ~~{ $host }?]
remove-host-body = [Ƀéţţéŗɱ ƒöŗĝéţš ţĥïš ĥöšţ àñđ ïţš šàṽéđ çŗéđéñţïàļš. Öþéñ ţàƀš šţàÿ çöññéçţéđ.~~~~~~~~~~~~~~~~~~~~]

## Failures (docs/DESIGN.md section 5.9)

error-auth-failed = [Ţĥé šéŗṽéŗ ŗéĵéçţéđ ţĥé šàṽéđ çŗéđéñţïàļš ƒöŗ ~~~~~~~~~~~~{ $host }. Çĥéçķ ţĥéɱ, ţĥéñ ŗéţŗÿ.~~~~~~]
error-unreachable = [Çöüļđ ñöţ ŗéàçĥ ~~~~{ $host }. Çĥéçķ ţĥé àđđŗéšš àñđ ţĥé ñéţŵöŗķ, ţĥéñ ŗéţŗÿ.~~~~~~~~~~~~]
error-host-key-changed = [Ţĥé ĥöšţ ķéÿ ƒöŗ ~~~~{ $host } çĥàñĝéđ. Ƀéţţéŗɱ šţöþþéđ ţĥé çöññéçţïöñ àñđ šéñţ ñö çŗéđéñţïàļš.~~~~~~~~~~~~~~~~~]
error-host-key-rejected = [Ţĥé ĥöšţ ķéÿ ƒöŗ ~~~~{ $host } ŵàš ŗéĵéçţéđ. Ƀéţţéŗɱ đïđ ñöţ šéñđ çŗéđéñţïàļš.~~~~~~~~~~~~]
error-session-closed = [Ţĥé šéššïöñ ïš çļöšéđ.~~~~~~]
error-not-found = [Ţĥàţ ĥöšţ ñö ļöñĝéŗ éẋïšţš.~~~~~~~]
error-invalid-input = [Šöɱé ṽàļüéš àŗé ñöţ ṽàļïđ. Çĥéçķ ţĥé ƒöŗɱ àñđ ţŗÿ àĝàïñ.~~~~~~~~~~~~~~]
error-not-implemented = [Ţĥïš àçţïöñ ïš ñöţ àṽàïļàƀļé ïñ ţĥïš ƀüïļđ.~~~~~~~~~~~]
error-unknown = [Ƀéţţéŗɱ çöüļđ ñöţ çöɱþļéţé ţĥïš àçţïöñ. Ţŗÿ àĝàïñ.~~~~~~~~~~~~~]

## Command palette (docs/DESIGN.md section 5.11)

palette-label = [Çöɱɱàñđ þàļéţţé~~~~~]
palette-placeholder = [Šéàŗçĥ ĥöšţš àñđ àçţïöñš~~~~~~~]
palette-results-label = [Ŗéšüļţš~~~]
palette-group-hosts = [Ĥöšţš~~]
palette-group-actions = [Àçţïöñš~~~]
palette-empty = [Ñö ɱàţçĥéš ƒöŗ "~~~~{ $query }".]
palette-suggest-new-host = [Ñéŵ ĥöšţ ñàɱéđ "~~~~{ $query }"]
palette-footer-move = [Ɱöṽé~~]
palette-footer-run = [Ŗüñ~]
palette-footer-new-tab = [Ŗüñ ïñ ñéŵ ţàƀ~~~~]
palette-footer-close = [Çļöšé~~]

## Lock screen, sync and rotation (Planned, M1; kept for the vault screens)

lock-title = [Ļöçķéđ ṽàüļţ~~~~]
lock-password-label = [Ɱàšţéŗ þàššŵöŗđ~~~~~]
lock-unlock-button = [Üñļöçķ~~]
sync-pending-count = [{ $count ->
        [one] { NUMBER($count) } çĥàñĝé ŵàïţïñĝ ţö šÿñç~~~~~~
       *[other] { NUMBER($count) } çĥàñĝéš ŵàïţïñĝ ţö šÿñç~~~~~~
    }]
rotation-help-text = [Çŗéàţéš à ñéŵ ŗéçöṽéŗÿ çöđé àñđ ŗé-éñçŗÿþţš ţĥé ṽàüļţ. Öļđ çöđéš šţöþ ŵöŗķïñĝ. Çöþïéš öƒ öļđ çïþĥéŗţéẋţ ĥéļđ ƀÿ à ƀàçķéñđ öŗ ƀàçķüþ šţàÿ ŗéàđàƀļé ŵïţĥ ţĥé öļđ ķéÿ.~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~]

## Key names (the palette footer and menus)

key-enter = [Éñţéŗ~~]
key-shift-enter = [Šĥïƒţ Éñţéŗ~~~]
key-escape = [Éšç~]
key-up = [↑]
key-down = [↓]

## Hosts, quick connect, menus, terminal header and status bar (docs/DESIGN.md sections 4, 5.1 and 5.9)

hosts-toolbar-label = [Ĥöšţ àçţïöñš~~~~]
hosts-new-options-label = [Ɱöŗé ŵàÿš ţö àđđ à ĥöšţ~~~~~~]
host-more-label = [Àçţïöñš ƒöŗ ~~~{ $host }]
action-import-hosts = [Ïɱþöŗţ ĥöšţš~~~~]
action-new-group = [Ñéŵ ĝŗöüþ~~~]
action-quick-connect = [Ǫüïçķ çöññéçţ~~~~]
action-copy-address = [Çöþÿ àđđŗéšš~~~~]
action-new-tab-menu = [Ñéŵ ţàƀ öþţïöñš~~~~]
tag-planned-m2 = [Þļàññéđ (Ɱ2)~~~]
quick-connect-title = [Ǫüïçķ çöññéçţ~~~~]
quick-connect-note = [Ǫüïçķ çöññéçţ đöéš ñöţ šàṽé ţĥé ĥöšţ. Ƀéţţéŗɱ çŗéàţéš à ţéɱþöŗàŗÿ ŗéçöŗđ ƒöŗ ţĥïš çöññéçţïöñ àñđ ŗéɱöṽéš ïţ öñçé ţĥé çöññéçţïöñ öþéñš.~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~]
quick-connect-field = [Àđđŗéšš~~~]
quick-connect-hint = [Ƒöŗɱàţ: üšéŗ@ĥöšţ, öŗ üšéŗ@ĥöšţ:þöŗţ. Ƒöŗ éẋàɱþļé đéþļöÿ@10.0.4.11.~~~~~~~~~~~~~~]
quick-error-format = [Éñţéŗ ţĥé àđđŗéšš àš üšéŗ@ĥöšţ, öŗ àš üšéŗ@ĥöšţ:þöŗţ.~~~~~~~~~~~~~]
quick-error-user = [Éñţéŗ à üšéŗ ñàɱé ƀéƒöŗé ţĥé @ šïĝñ.~~~~~~~~~]
quick-error-host = [Éñţéŗ à ĥöšţ ñàɱé öŗ àñ ÏÞ àđđŗéšš àƒţéŗ ţĥé @ šïĝñ. Àñ ÏÞṽ6 àđđŗéšš ĝöéš ïñ šǫüàŗé ƀŗàçķéţš.~~~~~~~~~~~~~~~~~~~~~~]
quick-error-port = [Üšé à ñüɱƀéŗ ƒŗöɱ 1 ţö 65535 àƒţéŗ ţĥé çöļöñ.~~~~~~~~~]
host-picker-title = [Çĥööšé à ĥöšţ~~~~]
host-picker-body = [Ţĥé ĥöšţ öþéñš ïñ à ñéŵ ţàƀ.~~~~~~~]
host-picker-empty = [Ñö ĥöšţš ÿéţ. Àđđ à ĥöšţ ƒïŗšţ, ţĥéñ öþéñ ïţ ïñ à ţàƀ.~~~~~~~~~~~~]
term-search-label = [Šéàŗçĥ öüţþüţ~~~~]
term-sftp-label = [ŠƑŢÞ þàñéļ~~~]
term-more-label = [Ɱöŗé àçţïöñš~~~~]
status-size = [{ $cols } × { $rows }]
status-size-label = [Ţéŗɱïñàļ šïžé~~~~]
status-encoding-label = [Ţéẋţ éñçöđïñĝ~~~~]
status-latency-label = [Ļàţéñçÿ~~~]
sftp-placeholder-title = [ŠƑŢÞ þàñéļ~~~]
sftp-placeholder-body = [Ţĥé ƒïļé þàñéļ àŗŗïṽéš ïñ Ɱ2. Ïţš šĥöŗţçüţ šĥöŵš àñđ ĥïđéš ţĥïš þļàçé.~~~~~~~~~~~~~~~~~]
