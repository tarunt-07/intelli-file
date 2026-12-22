import React, { useEffect, useMemo, useRef, useState } from 'react';
import { FigmaIcon, FigmaIconName } from '../common/FigmaIcon';
import { apiClient } from '../../api/client';
import { AuthUser, PrivacyPolicy } from '../../api/types';

interface Props {
  user: AuthUser;
  token: string | null;
  onComplete: () => void;
}

const LOADING_STEPS = [
  'Verifying your encrypted local database...',
  'Hashing session tokens with SHA-256...',
  'Checking isolated offline storage...',
  'Confirming zero network telemetry...',
  'Loading privacy commitments & permissions...',
];

const SECURITY_LABELS: Record<string, string> = {
  password_hashing: 'Password hashing',
  vault_encryption: 'Vault encryption',
  share_kdf: 'Share key derivation',
  session_storage: 'Session storage',
  network: 'Network',
  database: 'Database',
};

export const PrivacyOnboarding: React.FC<Props> = ({ user, token, onComplete }) => {
  const [phase, setPhase] = useState<'loading' | 'ready' | 'error'>('loading');
  const [policy, setPolicy] = useState<PrivacyPolicy | null>(null);
  const [permissions, setPermissions] = useState<Record<string, boolean>>({});
  const [agreed, setAgreed] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState('');
  const [loadError, setLoadError] = useState('');
  const [stepIndex, setStepIndex] = useState(0);
  const [reloadNonce, setReloadNonce] = useState(0);
  const cardRef = useRef<HTMLDivElement>(null);

  // Cycle the loading status lines.
  useEffect(() => {
    if (phase !== 'loading') return;
    const id = window.setInterval(() => {
      setStepIndex((i) => (i + 1) % LOADING_STEPS.length);
    }, 620);
    return () => window.clearInterval(id);
  }, [phase]);

  // Fetch policy + enforce a calm minimum loading time so the animation reads well.
  useEffect(() => {
    let cancelled = false;
    setPhase('loading');
    setLoadError('');
    const started = Date.now();

    apiClient
      .getPrivacyPolicy(token)
      .then((data) => {
        if (cancelled) return;
        const wait = Math.max(0, 2300 - (Date.now() - started));
        window.setTimeout(() => {
          if (cancelled) return;
          const map: Record<string, boolean> = {};
          data.permissions.forEach((p) => {
            map[p.key] = p.granted;
          });
          setPolicy(data);
          setPermissions(map);
          setAgreed(!!data.accepted);
          setPhase('ready');
        }, wait);
      })
      .catch((err) => {
        if (cancelled) return;
        setLoadError(err?.message || 'Could not load the privacy policy.');
        setPhase('error');
      });

    return () => {
      cancelled = true;
    };
  }, [token, reloadNonce]);

  const grantedCount = useMemo(
    () => Object.values(permissions).filter(Boolean).length,
    [permissions]
  );
  const totalPermissions = policy?.permissions.length ?? 0;

  const togglePermission = (key: string) => {
    setPermissions((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const handleAccept = async () => {
    if (!policy || !agreed || submitting) return;
    setSubmitting(true);
    setError('');
    try {
      await apiClient.acceptPrivacy(policy.version, permissions, token);
      onComplete();
    } catch (err: any) {
      setError(err?.message || 'Could not save your privacy preferences. Please try again.');
    } finally {
      setSubmitting(false);
    }
  };

  if (phase === 'loading') {
    return (
      <div className="privacy-onboarding" role="status" aria-live="polite">
        <div className="orb orb-primary" />
        <div className="orb orb-secondary" />
        <div className="noise" />
        <div className="privacy-loader">
          <div className="privacy-shield-orb" aria-hidden="true">
            <span className="privacy-ring r1" />
            <span className="privacy-ring r2" />
            <span className="privacy-ring r3" />
            <span className="privacy-shield-core">
              <FigmaIcon name="shieldCheck" size={34} />
            </span>
          </div>

          <div className="privacy-loader-brand">
            FILE XTRACTOR <span>·</span> PRIVATE WORKSPACE
          </div>
          <h1>Securing your workspace</h1>
          <p className="privacy-loader-step" key={stepIndex}>
            {LOADING_STEPS[stepIndex]}
          </p>

          <div className="privacy-progress" aria-hidden="true">
            <span />
          </div>

          <div className="privacy-chips">
            <span>
              <FigmaIcon name="shield" size={12} /> Offline only
            </span>
            <span>
              <FigmaIcon name="lock" size={12} /> AES-256-GCM
            </span>
            <span>
              <FigmaIcon name="key" size={12} /> Argon2id
            </span>
            <span>
              <FigmaIcon name="eyeOff" size={12} /> Zero telemetry
            </span>
          </div>

          <p className="privacy-loader-foot">
            Your files never leave this device · Preparing {user.display_name || user.username}'s
            secure session
          </p>
        </div>
      </div>
    );
  }

  if (phase === 'error' || !policy) {
    return (
      <div className="privacy-onboarding" role="alert">
        <div className="orb orb-primary" />
        <div className="orb orb-secondary" />
        <div className="noise" />
        <div className="privacy-loader">
          <div className="privacy-shield-orb small" aria-hidden="true">
            <span className="privacy-shield-core error">
              <FigmaIcon name="alert" size={28} />
            </span>
          </div>
          <h1>Could not verify your privacy policy</h1>
          <p className="privacy-loader-step">{loadError || 'The local privacy service did not respond.'}</p>
          <button
            type="button"
            className="privacy-retry"
            onClick={() => setReloadNonce((n) => n + 1)}
          >
            <FigmaIcon name="refresh" size={15} /> Try again
          </button>
        </div>
      </div>
    );
  }

  const wasAccepted = policy.accepted;

  return (
    <div className="privacy-onboarding">
      <div className="orb orb-primary" />
      <div className="orb orb-secondary" />
      <div className="noise" />

      <div className="privacy-card" ref={cardRef}>
        <div className="privacy-card-head">
          <div className="privacy-head-row">
            <span className="privacy-badge">
              <FigmaIcon name="shieldCheck" size={13} /> PRIVACY &amp; DATA PROTECTION
            </span>
            <span className="privacy-user">
              <span className="privacy-user-dot">
                {(user.display_name || user.username).slice(0, 1).toUpperCase()}
              </span>
              {user.display_name || user.username} <em>@{user.username}</em>
            </span>
          </div>
          <h1>Your files stay yours.</h1>
          <p>
            Before we open your workspace: here is exactly how FILE XTRACTOR stores your data, and
            what you allow it to do on this device. Everything below runs locally — nothing is
            uploaded, synced, or tracked.
          </p>
        </div>

        <div className="privacy-card-body">
          <section aria-label="Privacy commitments">
            <div className="privacy-section-title">
              <span>Our commitments</span>
              <small>Policy v{policy.version} · revised {policy.updated_at}</small>
            </div>
            <div className="privacy-sections">
              {policy.sections.map((section) => (
                <article key={section.title} className="privacy-section">
                  <span className="privacy-section-icon">
                    <FigmaIcon name={section.icon as FigmaIconName} size={17} />
                  </span>
                  <div>
                    <strong>{section.title}</strong>
                    <p>{section.body}</p>
                  </div>
                </article>
              ))}
            </div>
          </section>

          <section aria-label="Security architecture">
            <div className="privacy-section-title">
              <span>How your data is protected</span>
              <small>Local security stack</small>
            </div>
            <div className="privacy-secgrid">
              {Object.entries(policy.security).map(([key, value]) => (
                <div key={key} className="privacy-secitem">
                  <small>{SECURITY_LABELS[key] || key.replace(/_/g, ' ')}</small>
                  <strong>{value}</strong>
                </div>
              ))}
            </div>
          </section>

          <section aria-label="Permissions you grant">
            <div className="privacy-section-title">
              <span>Permissions you allow</span>
              <small>
                {grantedCount} of {totalPermissions} enabled · change anytime
              </small>
            </div>
            <div className="privacy-permissions">
              {policy.permissions.map((perm) => {
                const on = !!permissions[perm.key];
                return (
                  <div key={perm.key} className={`privacy-perm ${on ? 'on' : ''}`}>
                    <span className="privacy-perm-icon">
                      <FigmaIcon name={perm.icon as FigmaIconName} size={16} />
                    </span>
                    <div className="privacy-perm-copy">
                      <strong>
                        {perm.label}
                        {perm.required && <i>Required</i>}
                      </strong>
                      <p>{perm.description}</p>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={on}
                      aria-label={`${perm.label}: ${on ? 'allowed' : 'blocked'}`}
                      className={`privacy-switch ${on ? 'on' : ''}`}
                      onClick={() => togglePermission(perm.key)}
                    >
                      <span />
                    </button>
                  </div>
                );
              })}
            </div>
            <p className="privacy-hint">
              <FigmaIcon name="alert" size={12} />
              Turned-off permissions simply disable those local features; your existing files and
              vault stay untouched. You can revise these choices any time.
            </p>
          </section>

          {wasAccepted && policy.accepted_at && (
            <p className="privacy-prev">
              <FigmaIcon name="check" size={12} />
              You previously accepted this policy on {new Date(policy.accepted_at).toLocaleString()}.
              Review your permissions and continue.
            </p>
          )}
        </div>

        <div className="privacy-card-foot">
          <label className={`privacy-agree ${agreed ? 'checked' : ''}`}>
            <input
              type="checkbox"
              checked={agreed}
              onChange={(e) => setAgreed(e.target.checked)}
            />
            <span className="privacy-checkbox">
              <FigmaIcon name="check" size={12} />
            </span>
            <span>
              I have read and accept the <strong>Privacy &amp; Data Protection Policy</strong> and
              the permissions I selected above.
            </span>
          </label>

          {error && (
            <div className="privacy-error" role="alert">
              <FigmaIcon name="alert" size={13} /> {error}
            </div>
          )}

          <div className="privacy-foot-row">
            <span className="privacy-foot-note">
              <FigmaIcon name="lock" size={12} /> Encrypted on-device · no cloud dependency
            </span>
            <button
              type="button"
              className="privacy-enter"
              disabled={!agreed || submitting}
              onClick={handleAccept}
            >
              <FigmaIcon name={submitting ? 'refresh' : 'shieldCheck'} size={16} />
              {submitting ? 'Securing...' : wasAccepted ? 'Continue to workspace' : 'Accept & enter workspace'}
              {!submitting && <FigmaIcon name="arrowRight" size={15} />}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
