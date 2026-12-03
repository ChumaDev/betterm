// The command palette (docs/DESIGN.md section 5.11, Ctrl K). The input is a combobox that drives a listbox through
// aria-activedescendant, so the focus stays in the input. Arrow keys move, Enter runs, Shift Enter runs in a new tab,
// and Escape closes. Focus is trapped while the palette is open and restored when it closes.
import { useEffect, useMemo, useState, type KeyboardEvent } from 'react';
import { useI18n } from '../i18n/loader';
import { filterPaletteItems, highlightSegments, parseQuery, type PaletteItem } from '../state/palette';
import { Dialog } from './Dialog';
import { Icon, cx } from './primitives';

interface CommandPaletteProps {
  items: PaletteItem[];
  onRun: (item: PaletteItem, inNewTab: boolean) => void;
  onClose: () => void;
}

export function CommandPalette({ items, onRun, onClose }: CommandPaletteProps) {
  const { t } = useI18n();
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);

  const term = query.replace(/^[>@]/, '').trim();
  const matches = useMemo(() => filterPaletteItems(items, query), [items, query]);
  // With no match the design shows the message and offers one row that creates a host with the typed name.
  const suggestion = useMemo<PaletteItem | null>(() => {
    if (matches.length > 0 || term === '' || parseQuery(query).scope === 'hosts') return null;
    return {
      kind: 'action',
      id: 'suggest-new-host',
      action: 'new-host',
      title: t('palette-suggest-new-host', { query: term }),
      presetName: term,
    };
  }, [matches, query, term, t]);
  const noMatch = matches.length === 0 && term !== '';
  const results: PaletteItem[] = suggestion ? [suggestion] : matches;

  const current = Math.min(active, Math.max(results.length - 1, 0));
  const activeItem = results[current];
  const optionId = (index: number) => `palette-option-${index}`;

  // The list scrolls, so the selected row is brought into view when the arrow keys move past its edge.
  useEffect(() => {
    document.getElementById(optionId(current))?.scrollIntoView?.({ block: 'nearest' });
  }, [current]);

  function changeQuery(value: string) {
    setQuery(value);
    setActive(0);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (results.length === 0) return;
      const step = event.key === 'ArrowDown' ? 1 : -1;
      setActive((current + step + results.length) % results.length);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      if (activeItem) onRun(activeItem, event.shiftKey);
    }
  }

  return (
    <Dialog labelledBy="palette-label" onClose={onClose} variant="palette">
      <h2 id="palette-label" className="sr-only">
        {t('palette-label')}
      </h2>
      <div className="pal-input">
        <Icon name="search" className="pal-icon" />
        <input
          type="text"
          role="combobox"
          aria-expanded="true"
          aria-controls="palette-results"
          aria-autocomplete="list"
          aria-activedescendant={activeItem ? optionId(current) : undefined}
          aria-label={t('palette-placeholder')}
          placeholder={t('palette-placeholder')}
          value={query}
          onChange={(event) => changeQuery(event.target.value)}
          onKeyDown={handleKeyDown}
          autoComplete="off"
          spellCheck={false}
          data-initial-focus
        />
        <kbd>{t('key-escape')}</kbd>
      </div>

      <ul id="palette-results" role="listbox" aria-label={t('palette-results-label')} className="pal-list">
        {noMatch && (
          <li role="presentation" className="pal-empty">
            {t('palette-empty', { query: term })}
          </li>
        )}
        {results.map((item, index) => {
          const previous = results[index - 1];
          const groupStart = previous === undefined || previous.kind !== item.kind;
          const selected = index === current;
          return (
            <li key={item.id} role="presentation">
              {groupStart && (
                <div role="presentation" className="pal-group">
                  {item.kind === 'host' ? t('palette-group-hosts') : t('palette-group-actions')}
                </div>
              )}
              <div
                id={optionId(index)}
                role="option"
                aria-selected={selected}
                className={cx('pal-item', selected && 'is-selected')}
                onMouseMove={() => setActive(index)}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => onRun(item, false)}
              >
                <Icon name={item.kind === 'host' ? 'host' : 'command'} className="pal-item-icon" />
                <span className="pal-main">
                  <span className="pal-title">
                    {highlightSegments(item.title, query).map((segment, position) =>
                      segment.match ? (
                        <mark key={position} className="match">
                          {segment.text}
                        </mark>
                      ) : (
                        <span key={position}>{segment.text}</span>
                      ),
                    )}
                  </span>
                  {item.kind === 'host' && <span className="pal-sub mono">{item.subtitle}</span>}
                </span>
                {item.kind === 'action' && item.shortcut ? <kbd className="pal-shortcut">{item.shortcut}</kbd> : null}
              </div>
            </li>
          );
        })}
      </ul>

      <div className="pal-foot">
        <span>
          <kbd>{t('key-up')}</kbd>
          <kbd>{t('key-down')}</kbd> {t('palette-footer-move')}
        </span>
        <span>
          <kbd>{t('key-enter')}</kbd> {t('palette-footer-run')}
        </span>
        <span>
          <kbd>{t('key-shift-enter')}</kbd> {t('palette-footer-new-tab')}
        </span>
        <span>
          <kbd>{t('key-escape')}</kbd> {t('palette-footer-close')}
        </span>
      </div>
    </Dialog>
  );
}
