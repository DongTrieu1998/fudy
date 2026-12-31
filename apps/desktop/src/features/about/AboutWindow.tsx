import { useEffect, useState } from 'react';

import { appVersion } from '../../api/app';
import { t } from '../../i18n';
import './about.css';

export function AboutWindow() {
  const [version, setVersion] = useState<string>();
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    appVersion().then(setVersion, (error: unknown) => {
      console.error('cannot read the version', error);
      setFailed(true);
    });
  }, []);

  return (
    <main className="about">
      <h1>Fudy</h1>
      <p>{t('about.tagline')}</p>
      {version !== undefined && <p className="about-version">{t('about.version', { version })}</p>}
      {failed && <p role="alert">{t('about.versionError')}</p>}
    </main>
  );
}
