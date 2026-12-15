const paths = {
  ai: "M10 3Q10 12 2 13Q10 14 10 22Q11 14 19 13Q11 12 10 3ZM18 2v7m-3.5-3.5h7",
  panel: "M3 4h18v16H3z M10 4v16",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6",
  book: "M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14",
  plus: "M5 12h14M12 5v14",
  down: "m6 9 6 6 6-6",
  more: "M5 12h.5m6.25 0h.5m6.25 0h.5",
  file: "M14 3H5v18h14V8l-5-5v5h5M9 12h6m-6 4h5",
  edit: "m4 15 13-13 5 5-13 13-6 1 1-6ZM14 5l5 5",
  split: "M3 4h18v16H3zM12 4v16",
  eye: "M2 12q10-16 20 0-10 16-20 0ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
  save: "M4 4h13l3 3v13H4zM8 4v6h8V4m-8 16v-6h8v6",
  check: "m5 12 4 4 10-10",
  upload: "M4 15v5h16v-5M12 15V3m-5 5 5-5 5 5",
  download: "M4 15v5h16v-5M12 3v12m-5-5 5 5 5-5",
  focus: "M3 9V3h6m6 0h6v6M3 15v6h6m6 0h6v-6",
  close: "M5 5l14 14M19 5 5 19",
  list: "M8 6h13M8 12h13M8 18h13M3 6h.5M3 12h.5M3 18h.5",
  quote: "M4 6h6v6Q10 18 5 19M4 6v6h6m5-6h6v6q0 6-5 7m-1-13v6h6",
  code: "m7 7-5 5 5 5m10-10 5 5-5 5M14 4l-4 16",
  line: "M3 12h18",
  trash: "M3 6h18M6 6l1 15h10l1-15M9 6V3h6v3m-5 4v7m4-7v7",
  help: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9 9a3 3 0 1 1 5 2.2Q12 12 12 14m0 3h.1",
  lock: "M5 10h14v11H5ZM8 10V7a4 4 0 1 1 8 0v3m-4 5v2",
  library: "M3 4v16M8 4v16m4-15 5-1 4 15-5 1z",
};
export function Icon({ name }: { name: keyof typeof paths }) {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={name === "more" ? 3 : 1.7}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={paths[name]} />
    </svg>
  );
}
