import React, { useMemo, useState } from 'react';
import { FigmaIcon } from '../common/FigmaIcon';
import { apiClient } from '../../api/client';
import { AuthUser } from '../../api/types';

interface LoginPortalProps {
  hasUsers: boolean;
  userCount: number;
  onAuthenticated: (user: AuthUser, token: string) => void;
}

const passwordScore = (value: string): { score: number; label: string; color: string } => {
  let score = 0;
  if (value.length >= 6) score += 1;
  if (value.length >= 10) score += 1;
  if (/[A-Z]/.test(value) && /[a-z]/.test(value)) score += 1;
  if (/\d/.test(value)) score += 1;
  if (/[^A-Za-z0-9]/.test(value)) score += 1;
  const capped = Math.min(score, 4);
  if (capped <= 1) return { score: capped, label: 'Weak', color: '#f43f5e' };
  if (capped === 2) return { score: capped, label: 'Fair', color: '#f59e0b' };
  if (capped === 3) return { score: capped, label: 'Strong', color: '#38bdf8' };
  return { score: capped, label: 'Excellent', color: '#34d399' };
};

export const LoginPortal: React.FC<LoginPortalProps> = ({ hasUsers, userCount, onAuthenticated }) => {
  const [mode, setMode] = useState<'login' | 'register'>(hasUsers ? 'login' : 'register');
  const [username, setUsername] = useState('');
  const [displayName, setDisplayName] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [showPassword, setShowPassword] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [capsLock, setCapsLock] = useState(false);

  const strength = useMemo(() => passwordScore(password), [password]);
  const isRegister = mode === 'register';
  const isFirstRun = !hasUsers;

  const switchMode = (next: 'login' | 'register') => {
    setMode(next);
    setError('');
    setPassword('');
    setConfirmPassword('');
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    const cleanUser = username.trim().toLowerCase();

    if (!cleanUser) {
      setError('Please enter your username.');
      return;
    }
    if (!password) {
      setError('Please enter your password.');
      return;
    }

    if (isRegister) {
      if (cleanUser.length < 3) {
        setError('Username must be at least 3 characters long.');
        return;
      }
      if (password.length < 6) {
        setError('Password must be at least 6 characters long.');
        return;
      }
      if (password !== confirmPassword) {
        setError('Passwords do not match.');
        return;
      }
    }

    setLoading(true);
    try {
      const res = isRegister
        ? await apiClient.register(cleanUser, password, displayName.trim() || undefined, email.trim() || undefined)
        : await apiClient.login(cleanUser, password);
      onAuthenticated(res.user, res.token);
    } catch (err: any) {
      setError(err?.message || 'Authentication failed. Please try again.');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="auth-shell">
      <div className="orb orb-primary" />
      <div className="orb orb-secondary" />
      <div className="noise" />

      <div className="auth-card">
        {/* Branding panel */}
        <div className="auth-brand-panel">
          <div className="auth-brand-row">
            <span className="brand-icon">
              <FigmaIcon name="logo" size={20} />
            </span>
            <span
              className="font-brigold text-2xl"
              style={{ fontFamily: "'Brigold', 'Brigold DEMO', sans-serif" }}
            >
              i file
            </span>
          </div>

          <div className="auth-hero-copy">
            <span className="auth-eyebrow">FILE XTRACTOR · LOCAL ACCESS</span>
            <h1>Your private file intelligence workspace.</h1>
            <p>
              Sign in to search, index and securely share files. Every credential stays on this
              machine — nothing ever leaves your device.
            </p>
          </div>

          <div className="auth-feature-list">
            <div>
              <span><FigmaIcon name="shieldCheck" size={16} /></span>
              <div>
                <strong>Argon2id credentials</strong>
                <small>Passwords are salted and memory-hard hashed locally.</small>
              </div>
            </div>
            <div>
              <span><FigmaIcon name="key" size={16} /></span>
              <div>
                <strong>AES-256-GCM sharing vault</strong>
                <small>Encrypt any file and hand over a one-time decryption key.</small>
              </div>
            </div>
            <div>
              <span><FigmaIcon name="lock" size={16} /></span>
              <div>
                <strong>100% offline</strong>
                <small>Zero cloud calls, zero telemetry, zero external sockets.</small>
              </div>
            </div>
          </div>

          <div className="auth-brand-foot">
            <span className="auth-pulse" />
            <span>Local session · {userCount} registered {userCount === 1 ? 'account' : 'accounts'}</span>
          </div>
        </div>

        {/* Form panel */}
        <div className="auth-form-panel">
          <div className="auth-form-head">
            <span className="auth-mode-badge">
              {isFirstRun ? 'First-time setup' : isRegister ? 'Create account' : 'Welcome back'}
            </span>
            <h2>{isFirstRun ? 'Create your administrator account' : isRegister ? 'Register a local user' : 'Sign in to continue'}</h2>
            <p>
              {isFirstRun
                ? 'This first account becomes the workspace administrator on this device.'
                : isRegister
                ? 'Each person using this app gets their own isolated login and vault.'
                : 'Authenticate to unlock the file workspace and your secure vault.'}
            </p>
          </div>

          {error && (
            <div className="auth-error" role="alert">
              <FigmaIcon name="alert" size={15} />
              <span>{error}</span>
            </div>
          )}

          <form onSubmit={handleSubmit} className="auth-form">
            <label className="auth-field">
              <span>Username</span>
              <div className="auth-input-wrap">
                <FigmaIcon name="person" size={15} />
                <input
                  type="text"
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  placeholder="e.g. tarun"
                  autoComplete="username"
                  autoCapitalize="none"
                  spellCheck={false}
                  autoFocus
                />
              </div>
            </label>

            {isRegister && (
              <>
                <label className="auth-field">
                  <span>Display name <em>optional</em></span>
                  <div className="auth-input-wrap">
                    <FigmaIcon name="sparkles" size={15} />
                    <input
                      type="text"
                      value={displayName}
                      onChange={(e) => setDisplayName(e.target.value)}
                      placeholder="How should we greet you?"
                      autoComplete="name"
                    />
                  </div>
                </label>

                <label className="auth-field">
                  <span>Email <em>optional</em></span>
                  <div className="auth-input-wrap">
                    <FigmaIcon name="file" size={15} />
                    <input
                      type="email"
                      value={email}
                      onChange={(e) => setEmail(e.target.value)}
                      placeholder="name@example.com"
                      autoComplete="email"
                    />
                  </div>
                </label>
              </>
            )}

            <label className="auth-field">
              <span>Password</span>
              <div className="auth-input-wrap">
                <FigmaIcon name="lock" size={15} />
                <input
                  type={showPassword ? 'text' : 'password'}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  onKeyUp={(e) => setCapsLock(e.getModifierState && e.getModifierState('CapsLock'))}
                  placeholder={isRegister ? 'At least 6 characters' : 'Enter your password'}
                  autoComplete={isRegister ? 'new-password' : 'current-password'}
                />
                <button
                  type="button"
                  className="auth-eye"
                  onClick={() => setShowPassword((v) => !v)}
                  title={showPassword ? 'Hide password' : 'Show password'}
                  aria-label={showPassword ? 'Hide password' : 'Show password'}
                >
                  <FigmaIcon name={showPassword ? 'eyeOff' : 'eye'} size={15} />
                </button>
              </div>
              {capsLock && <small className="auth-caps">Caps Lock is on</small>}
            </label>

            {isRegister && (
              <>
                <div className="auth-strength">
                  <div className="auth-strength-bars">
                    {[0, 1, 2, 3].map((idx) => (
                      <i
                        key={idx}
                        style={{
                          backgroundColor: idx < strength.score ? strength.color : 'rgba(255,255,255,0.08)',
                        }}
                      />
                    ))}
                  </div>
                  <span style={{ color: strength.color }}>{strength.label}</span>
                </div>

                <label className="auth-field">
                  <span>Confirm password</span>
                  <div className="auth-input-wrap">
                    <FigmaIcon name="shieldCheck" size={15} />
                    <input
                      type={showPassword ? 'text' : 'password'}
                      value={confirmPassword}
                      onChange={(e) => setConfirmPassword(e.target.value)}
                      placeholder="Repeat your password"
                      autoComplete="new-password"
                    />
                  </div>
                </label>
              </>
            )}

            <button type="submit" className="auth-submit" disabled={loading}>
              {loading ? (
                <>
                  <span className="auth-spinner" />
                  {isRegister ? 'Creating account...' : 'Verifying...'}
                </>
              ) : (
                <>
                  {isRegister ? (isFirstRun ? 'Create account & enter' : 'Register & enter') : 'Sign in'}
                  <FigmaIcon name="arrowRight" size={16} />
                </>
              )}
            </button>
          </form>

          <div className="auth-switch">
            {isRegister ? (
              <>
                Already have an account?
                <button type="button" onClick={() => switchMode('login')}>Sign in</button>
              </>
            ) : (
              <>
                New to this device?
                <button type="button" onClick={() => switchMode('register')}>
                  <FigmaIcon name="userPlus" size={13} /> Create account
                </button>
              </>
            )}
          </div>

          <div className="auth-security-note">
            <FigmaIcon name="shield" size={14} />
            <span>Credentials are verified locally with Argon2id. Sessions expire after 7 days.</span>
          </div>
        </div>
      </div>
    </div>
  );
};
