import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import axe from "axe-core";
import { beforeEach, describe, expect, it } from "vitest";
import i18n from "./i18n";
import { App } from "./App";

async function expectNoA11yViolations(container: HTMLElement) {
  const results = await axe.run(container, {
    rules: {
      // jsdom does not compute CSS color contrast from stylesheets
      "color-contrast": { enabled: false },
    },
  });
  expect(results.violations).toEqual([]);
}

describe("V2 Desktop App", () => {
  beforeEach(async () => {
    localStorage.clear();
    let meta = document.querySelector('meta[name="color-scheme"]');
    if (!meta) {
      meta = document.createElement("meta");
      meta.setAttribute("name", "color-scheme");
      document.head.appendChild(meta);
    }
    meta.setAttribute("content", "light dark");
    await i18n.changeLanguage("en");
  });

  it("switches live between English LTR and Hebrew RTL and updates document metadata", async () => {
    const { container } = render(<App />);

    expect(
      screen.getByRole("heading", { level: 1, name: "Google Photos Takeout Organizer" }),
    ).toBeInTheDocument();
    expect(document.documentElement.dir).toBe("ltr");
    expect(document.title).toContain("Select files");

    await expectNoA11yViolations(container);

    const langSelect = screen.getByLabelText("Language");
    fireEvent.change(langSelect, { target: { value: "he" } });

    expect(
      screen.getByRole("heading", { level: 1, name: "מארגן Google Photos Takeout" }),
    ).toBeInTheDocument();
    expect(document.documentElement.dir).toBe("rtl");
    expect(document.documentElement.lang).toBe("he");
    expect(document.title).toContain("בחירת קבצים");

    await expectNoA11yViolations(container);
  });

  it("persists theme selection and syncs meta color-scheme", async () => {
    render(<App />);

    const meta = document.querySelector('meta[name="color-scheme"]');
    expect(document.documentElement.dataset.theme).toBe("system");
    expect(meta?.getAttribute("content")).toBe("light dark");

    const themeSelect = screen.getByLabelText("Theme");
    fireEvent.change(themeSelect, { target: { value: "dark" } });
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(meta?.getAttribute("content")).toBe("dark");
    expect(localStorage.getItem("color-scheme")).toBe("dark");

    fireEvent.change(themeSelect, { target: { value: "light" } });
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(meta?.getAttribute("content")).toBe("light");
    expect(localStorage.getItem("color-scheme")).toBe("light");

    fireEvent.change(themeSelect, { target: { value: "system" } });
    expect(document.documentElement.dataset.theme).toBe("system");
    expect(meta?.getAttribute("content")).toBe("light dark");
    expect(localStorage.getItem("color-scheme")).toBeNull();
    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe("system");
    });
  });

  it("walks end-to-end through Source, Options (with collapsible Advanced), Run, and filterable Summary table", async () => {
    const { container } = render(<App />);

    // Step 1 validation before selecting archives
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/at least one Takeout ZIP/i);

    // Choose sample ZIPs and output folder (browser preview bridge)
    fireEvent.click(screen.getByRole("button", { name: /Choose ZIP files/i }));
    await waitFor(() => {
      expect(screen.getByText("takeout-20261215T0800-001.zip")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /Browse/i }));
    await waitFor(() => {
      const outInput = screen.getByLabelText("Destination folder") as HTMLInputElement;
      expect(outInput.value).toContain("Google Photos Organized");
    });

    fireEvent.click(screen.getByRole("button", { name: "Continue" }));

    // Step 2: Options + collapsible Advanced section
    expect(
      screen.getByRole("heading", { level: 2, name: /How should we organize/i }),
    ).toBeInTheDocument();

    const details = container.querySelector("details.disclosure-panel") as HTMLDetailsElement;
    expect(details).toBeTruthy();
    expect(details.open).toBe(false);

    // Verify no ExifTool jargon is surfaced in UI text
    expect(container.textContent?.toLowerCase()).not.toContain("exiftool");

    await expectNoA11yViolations(container);

    // Start preview run
    fireEvent.click(screen.getByRole("button", { name: /Start organizing/i }));

    // Wait for Step 4: Summary with per-file viewer
    await waitFor(
      () => {
        expect(
          screen.getByRole("heading", { level: 2, name: /Organization complete/i }),
        ).toBeInTheDocument();
      },
      { timeout: 3000 },
    );

    // Hebrew filename rendered cleanly in virtualized table
    expect(screen.getByText("טיול_אילת_2024.jpg")).toBeInTheDocument();

    // Filter to Errors only
    fireEvent.click(screen.getByRole("button", { name: /Errors \(1\)/i }));
    expect(screen.getByText("VID_20210402_broken.mp4")).toBeInTheDocument();
    expect(screen.queryByText("טיול_אילת_2024.jpg")).not.toBeInTheDocument();

    // Reset filter and search by Hebrew text
    fireEvent.click(screen.getByRole("button", { name: /All \(6\)/i }));
    fireEvent.change(screen.getByLabelText("Search files"), { target: { value: "אילת" } });
    expect(screen.getByText("טיול_אילת_2024.jpg")).toBeInTheDocument();
    expect(screen.queryByText("VID_20210402_broken.mp4")).not.toBeInTheDocument();

    await expectNoA11yViolations(container);
  });
});
