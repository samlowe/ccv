import "@testing-library/jest-dom/vitest";

// Mock @tauri-apps/api/core for all tests
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

// Mock @tauri-apps/api/app for version API
vi.mock("@tauri-apps/api/app", () => ({
  getVersion: vi.fn(() => Promise.resolve("0.2.11")),
}));
