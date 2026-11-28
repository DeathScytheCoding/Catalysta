// Minimal placeholder root component.
//
// The frontend is a pure view layer that talks to the Rust core through the
// Tauri adapter; business logic lives in the Rust core. See
// docs/MASTER-SPEC.md §3 for the architecture. This component is intentionally
// empty so the tooling (lint, typecheck, format, tests) can be verified before
// real UI is built.
function App(): JSX.Element {
  return <main className="app">Catalysta</main>;
}

export default App;
