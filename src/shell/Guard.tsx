import { Component, type ReactNode } from "react";

/** Keeps a tile or a page that fails to draw from taking the whole panel with it: shows `fallback` instead. */
export class Guard extends Component<{ fallback: ReactNode; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  render() {
    return this.state.failed ? this.props.fallback : this.props.children;
  }
}
