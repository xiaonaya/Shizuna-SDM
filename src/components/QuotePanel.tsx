export function QuotePanel() {
  return (
    <section className="panel quote-panel">
      <svg viewBox="0 0 300 70" className="quote-pulse" preserveAspectRatio="none" aria-hidden>
        <defs>
          <linearGradient id="quote-line" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0%" stopColor="var(--primary)" stopOpacity="0.1" />
            <stop offset="50%" stopColor="var(--primary)" stopOpacity="0.9" />
            <stop offset="100%" stopColor="var(--tertiary)" stopOpacity="0.2" />
          </linearGradient>
        </defs>
        <path
          d="M0 46H108l10-20 16 34 14-26 9 12H300"
          fill="none"
          stroke="url(#quote-line)"
          strokeWidth="2"
          strokeLinecap="round"
        />
      </svg>
      <p>“把等待交给它，把结果留给你。”</p>
      <span>SHIZUNA · ENGINE</span>
    </section>
  );
}
