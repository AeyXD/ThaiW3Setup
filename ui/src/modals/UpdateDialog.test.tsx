import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import type { AppInfo, UpdateCheckInfo } from "../lib/types";
import { UpdateDialog } from "./UpdateDialog";

beforeAll(() => {
  if (!HTMLDialogElement.prototype.showModal) {
    HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) {
      this.setAttribute("open", "");
    };
  }
  if (!HTMLDialogElement.prototype.close) {
    HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) {
      this.removeAttribute("open");
    };
  }
});

afterEach(() => {
  cleanup();
});

const APP_INFO: AppInfo = {
  name: "ThaiW3Setup",
  title: "Witcher 3 Remastered - ติดตั้งภาษาไทย",
  version: "0.7.1",
  dataDir: "C:\\Users\\test\\AppData\\Roaming\\ThaiW3Setup",
  assetsDir: "C:\\Program Files\\ThaiW3Setup\\assets",
  isPortable: false,
  isMacos: false,
};

function makeUpdateInfo(overrides: Partial<UpdateCheckInfo> = {}): UpdateCheckInfo {
  return {
    updateAvailable: false,
    currentVersion: "0.7.1",
    isPortable: false,
    isMacos: false,
    canInAppUpdate: false,
    release: null,
    ...overrides,
  };
}

describe("UpdateDialog", () => {
  it("shows checking state instead of up-to-date while checking", () => {
    render(
      <UpdateDialog
        open={true}
        onClose={vi.fn()}
        updateInfo={null}
        appInfo={APP_INFO}
        checking={true}
        error={null}
        onCheckAgain={vi.fn()}
      />,
    );

    expect(screen.getByText("กำลังตรวจสอบอัปเดต...")).toBeTruthy();
    expect(screen.getByText("กำลังตรวจสอบเวอร์ชันล่าสุดจาก GitHub...")).toBeTruthy();
    expect(screen.queryByText("โปรแกรมเป็นเวอร์ชันล่าสุดแล้ว")).toBeNull();
  });

  it("shows error banner and allows retrying when check fails", () => {
    const onCheckAgain = vi.fn();
    render(
      <UpdateDialog
        open={true}
        onClose={vi.fn()}
        updateInfo={null}
        appInfo={APP_INFO}
        checking={false}
        error="ไม่สามารถเชื่อมต่อ GitHub เพื่อตรวจสอบอัปเดตได้ (timeout)"
        onCheckAgain={onCheckAgain}
      />,
    );

    expect(screen.getByText("ตรวจสอบอัปเดตไม่สำเร็จ")).toBeTruthy();
    expect(screen.getByText(/ไม่สามารถเชื่อมต่อ GitHub/)).toBeTruthy();
    expect(screen.getByRole("button", { name: "เปิดหน้า Releases" })).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "ตรวจสอบอีกครั้ง" }));
    expect(onCheckAgain).toHaveBeenCalledTimes(1);
    expect(screen.queryByText("โปรแกรมเป็นเวอร์ชันล่าสุดแล้ว")).toBeNull();
  });

  it("shows up-to-date banner when check succeeded with no newer release", () => {
    const onCheckAgain = vi.fn();
    render(
      <UpdateDialog
        open={true}
        onClose={vi.fn()}
        updateInfo={makeUpdateInfo()}
        appInfo={APP_INFO}
        checking={false}
        error={null}
        onCheckAgain={onCheckAgain}
      />,
    );

    expect(screen.getByText("โปรแกรมเป็นเวอร์ชันล่าสุดแล้ว")).toBeTruthy();
    expect(screen.getByText("คุณกำลังใช้งาน ThaiW3Setup v0.7.1")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "ตรวจสอบอีกครั้ง" }));
    expect(onCheckAgain).toHaveBeenCalledTimes(1);
  });

  it("labels installer download as .exe for setup installs and .zip for portable", () => {
    const { rerender } = render(
      <UpdateDialog
        open={true}
        onClose={vi.fn()}
        updateInfo={makeUpdateInfo({
          updateAvailable: true,
          isPortable: false,
          release: {
            version: "0.7.2",
            notes: "Bug fixes",
            download_url: "https://github.com/FordenHillson/ThaiW3Setup/releases/download/v0.7.2/ThaiW3Setup-0.7.2-setup.exe",
            page_url: "https://github.com/FordenHillson/ThaiW3Setup/releases/tag/v0.7.2",
          },
        })}
        appInfo={APP_INFO}
        checking={false}
        error={null}
        onCheckAgain={vi.fn()}
      />,
    );

    expect(screen.getByRole("button", { name: "ดาวน์โหลดตัวติดตั้ง (.exe)" })).toBeTruthy();
    expect(screen.getByText(/ดาวน์โหลดไฟล์ตัวติดตั้ง \(\.exe\) แล้วรันติดตั้งทับเวอร์ชันเดิมได้ทันที/)).toBeTruthy();

    rerender(
      <UpdateDialog
        open={true}
        onClose={vi.fn()}
        updateInfo={makeUpdateInfo({
          updateAvailable: true,
          isPortable: true,
          release: {
            version: "0.7.2",
            notes: "Bug fixes",
            download_url: "https://github.com/FordenHillson/ThaiW3Setup/releases/download/v0.7.2/ThaiW3Setup-0.7.2.zip",
            page_url: "https://github.com/FordenHillson/ThaiW3Setup/releases/tag/v0.7.2",
          },
        })}
        appInfo={{ ...APP_INFO, isPortable: true }}
        checking={false}
        error={null}
        onCheckAgain={vi.fn()}
      />,
    );

    expect(screen.getByRole("button", { name: "ดาวน์โหลด (.zip)" })).toBeTruthy();
    expect(screen.getByText(/ดาวน์โหลดไฟล์ zip แล้วแตกทับโฟลเดอร์เดิม/)).toBeTruthy();
  });
});
