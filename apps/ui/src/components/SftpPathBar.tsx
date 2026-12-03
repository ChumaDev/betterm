// The breadcrumb of the folder the SFTP side panel shows (docs/DESIGN.md section 5.10). Each crumb but the last is a
// button that opens that folder. A gap in a long path is text, not a button, and the last crumb is the current folder.
import { useI18n } from '../i18n/loader';
import { breadcrumbSegments } from '../state/sftp';
import { Icon } from './primitives';

interface SftpPathBarProps {
  path: string;
  canAct: boolean;
  onCrumb: (path: string) => void;
}

export function SftpPathBar({ path, canAct, onCrumb }: SftpPathBarProps) {
  const { t } = useI18n();
  const crumbs = breadcrumbSegments(path);
  return (
    <nav className="sftp-crumbs" aria-label={t('sftp-breadcrumb-label')}>
      <ol>
        {crumbs.map((crumb, index) => {
          const last = index === crumbs.length - 1;
          return (
            <li key={`${index}-${crumb.name}`} className="sftp-crumb-item">
              {crumb.path === null ? (
                <span className="sftp-crumb-gap" aria-hidden="true">
                  {crumb.name}
                </span>
              ) : (
                <button
                  type="button"
                  className="sftp-crumb"
                  aria-current={last ? 'page' : undefined}
                  disabled={!canAct || last}
                  onClick={() => onCrumb(crumb.path ?? '/')}
                >
                  {crumb.name}
                </button>
              )}
              {!last && <Icon name="chevron-right" className="sftp-crumb-sep" />}
            </li>
          );
        })}
      </ol>
    </nav>
  );
}
