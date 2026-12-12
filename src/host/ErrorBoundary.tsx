import { Component, type ComponentChildren } from "preact";

interface Props {
  children: ComponentChildren;
}
interface State {
  error: string | null;
}

/** Keeps a crashing widget from blanking its window: shows a short message instead. */
export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(e: unknown): State {
    return { error: e instanceof Error ? e.message : String(e) };
  }

  componentDidCatch(e: unknown) {
    console.error("widget crashed", e);
  }

  render() {
    if (this.state.error) {
      return <div class="widget-error">Ce widget a rencontré une erreur.</div>;
    }
    return this.props.children;
  }
}
