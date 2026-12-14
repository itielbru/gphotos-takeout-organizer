import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "./i18n";
import { App } from "./App";

describe("App shell", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en");
  });

  it("renders in English LTR by default and switches live to Hebrew RTL", () => {
    render(<App />);

    expect(screen.getByRole("heading", { name: "Google Photos Takeout Organizer" })).toBeInTheDocument();
    expect(document.documentElement.dir).toBe("ltr");

    const langSelect = screen.getByLabelText("Language");
    fireEvent.change(langSelect, { target: { value: "he" } });

    expect(screen.getByRole("heading", { name: "מארגן Google Photos Takeout" })).toBeInTheDocument();
    expect(document.documentElement.dir).toBe("rtl");
    expect(document.documentElement.lang).toBe("he");
  });

  it("updates the semantic theme dataset attribute", () => {
    render(<App />);

    expect(document.documentElement.dataset.theme).toBe("system");

    const themeSelect = screen.getByLabelText("Theme");
    fireEvent.change(themeSelect, { target: { value: "dark" } });
    expect(document.documentElement.dataset.theme).toBe("dark");

    fireEvent.change(themeSelect, { target: { value: "light" } });
    expect(document.documentElement.dataset.theme).toBe("light");
  });
});
