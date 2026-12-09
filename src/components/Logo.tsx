import appLogo from "../assets/app-logo.png";

export function Logo({ size = 24 }: { size?: number }) {
  return (
    <span className="logo" style={{ width: size, height: size }}>
      <img
        className="logo-img"
        src={appLogo}
        width={size}
        height={size}
        alt=""
        draggable={false}
        aria-hidden
      />
    </span>
  );
}
