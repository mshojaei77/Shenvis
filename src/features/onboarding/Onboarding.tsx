import type { AtlasStudioStrings } from "../../i18n/strings";

interface OnboardingProps {
  strings: AtlasStudioStrings;
  onDismiss: () => void;
}

interface FeatureCard {
  title: string;
  body: string;
  emoji: string;
}

export default function Onboarding({ strings: t, onDismiss }: OnboardingProps) {
  const cards: FeatureCard[] = [
    { title: t.privacyCardTitle, body: t.privacyCardBody, emoji: "🔒" },
    { title: t.persianCardTitle, body: t.persianCardBody, emoji: "🇮🇷" },
    { title: t.freeCardTitle, body: t.freeCardBody, emoji: "♾️" },
  ];

  return (
    <div className="onboarding-overlay">
      <div className="card onboarding-card">
        <h1 className="onboarding-title">{t.appName}</h1>
        <div className="onboarding-cards">
          {cards.map((card) => (
            <div className="onboarding-feature" key={card.title}>
              <span className="onboarding-emoji" aria-hidden="true">
                {card.emoji}
              </span>
              <h3>{card.title}</h3>
              <p>{card.body}</p>
            </div>
          ))}
        </div>
        <div className="action-row">
          <button type="button" className="btn btn-primary" onClick={onDismiss}>
            {t.dismiss}
          </button>
        </div>
      </div>
    </div>
  );
}
