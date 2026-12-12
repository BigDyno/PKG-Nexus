import { useEffect, useState } from "react";
import { graph, scale, sample, type Point } from "./presentation";
export function Trace({ ms, rate }: { ms: number; rate: number }) {
  const [points, set] = useState<Point[]>([]);
  useEffect(() => {
    set((prev) => sample(prev, ms, rate));
  }, [ms, rate]);
  return (
    <div className="chart">
      <div className="scale">
        <span>{scale(points)} MiB/s</span>
        <span>60 s</span>
      </div>
      <span className="half">{scale(points) / 2}</span>
      <svg
        className="trace"
        role="img"
        aria-label="PC throughput over the last 60 seconds"
        viewBox="0 0 300 50"
        preserveAspectRatio="none"
      >
        <path
          d="M0 5H300M0 25H300M0 46H300"
          stroke="currentColor"
          opacity=".3"
          strokeDasharray="3 4"
        />
        <path
          d={graph(points)}
          stroke="currentColor"
          fill="none"
          vectorEffect="non-scaling-stroke"
          strokeWidth="1.8"
          strokeLinejoin="round"
        />
      </svg>
    </div>
  );
}
export function Parcel() {
  return (
    <svg
      aria-hidden="true"
      className="parcel"
      viewBox="0 0 234 96"
      fill="none"
      strokeWidth="1.6"
      strokeLinejoin="round"
      strokeLinecap="round"
    >
      <g stroke="#33495a">
        <path d="M14 58H60L84 44M49 77H77L89 69M150 55L171 43H213M155 64L172 74H191M65 24H80L92 31" />
        <circle cx="11" cy="58" r="3" />
        <circle cx="46" cy="77" r="3" />
        <circle cx="216" cy="43" r="3" />
        <circle cx="194" cy="74" r="3" />
        <circle cx="62" cy="24" r="3" />
      </g>
      <path
        d="M117 7L154 27V68L117 89L80 68V27Z"
        fill="#132632"
        stroke="#68e4c3"
      />
      <path d="M80 27L117 48L154 27L117 7Z" fill="#20463f" stroke="#68e4c3" />
      <path d="M117 48V89M99 17L136 37V51" stroke="#68e4c3" />
      <path
        d="M90 64V43L96 46L106 63V52L111 55V76L106 73L95 55V67Z"
        fill="#68e4c3"
      />
      <path d="M37 32h8m-4-4v8M181 18h8m-4-4v8M175 57h4" stroke="#68e4c3" />
    </svg>
  );
}
