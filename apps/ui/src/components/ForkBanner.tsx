// The banner at the top of the sidebar that shows how many forks need review, and opens the review (docs/DESIGN.md section
// 5.14). It is a persistent state, so it is a banner and not a dialog. It shows nothing when no fork is open.
import { useI18n } from '../i18n/loader';
import { Icon } from './primitives';

interface ForkBannerProps {
  count: number;
  onReview: () => void;
}

export function ForkBanner({ count, onReview }: ForkBannerProps) {
  const { t } = useI18n();
  if (count === 0) return null;
  return (
    <div className="banner banner-warning fork-banner" role="status">
      <Icon name="alert" className="banner-icon" />
      <p>{t('fork-banner-count', { count })}</p>
      <button type="button" className="btn btn-ghost btn-sm" onClick={onReview}>
        {t('action-review')}
      </button>
    </div>
  );
}
