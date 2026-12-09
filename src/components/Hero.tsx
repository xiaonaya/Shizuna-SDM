import { Activity, Clock3, HardDrive } from "lucide-react";
import type { Tick } from "../types";
import { formatBytes } from "../lib/format";
import { pickSlogan } from "../lib/slogans";
import { SpeedGauge } from "./SpeedGauge";

export function Hero({ tick }: { tick: Tick }) {
  const slogan = pickSlogan();

  return (
    <section className="hero">
      <div className="hero-copy">
        <div className="hero-top">
          <span className="eyebrow">SHIZUNA ENGINE</span>
          <span className="hero-sep" aria-hidden />
          <span className="hero-tag" key={slogan}>
            {slogan}
          </span>
        </div>
        <div className="hero-main">
          <h1>
            Shizuna<span className="hero-dot">.</span>
          </h1>
          <div className="hero-chips">
            <span className="m3-chip">
              <Activity size={13} />
              {tick.active} 活跃
            </span>
            <span className="m3-chip">
              <Clock3 size={13} />
              {tick.queued} 等待
            </span>
            <span className="m3-chip">
              <HardDrive size={13} />
              {formatBytes(tick.receivedToday)}
            </span>
          </div>
        </div>
      </div>
      <SpeedGauge speed={tick.aggregateSpeedBps} active={tick.active > 0} />
    </section>
  );
}
