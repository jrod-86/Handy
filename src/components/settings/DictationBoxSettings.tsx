import React from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";
import { Slider } from "../ui/Slider";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { Button } from "../ui/Button";

const ANIMATIONS = ["bars", "wave", "pulse", "ripple", "glow"] as const;

/** Fork: the dictation box's look, position and how long it stays. */
export const DictationBoxSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating, refreshSettings } =
    useSettings();
  const animation = getSetting("overlay_animation") ?? "bars";
  const linger = getSetting("overlay_linger_secs") ?? 15;
  const keepVisible = getSetting("overlay_keep_visible") ?? false;
  const custom = getSetting("overlay_custom_position") ?? null;

  return (
    <>
      <SettingContainer
        title={t("dictationBox.animation.title")}
        description={t("dictationBox.animation.description")}
        descriptionMode="tooltip"
        grouped
      >
        <Dropdown
          options={ANIMATIONS.map((value) => ({
            value,
            label: t(`dictationBox.animation.options.${value}`),
          }))}
          selectedValue={animation}
          onSelect={(value) => updateSetting("overlay_animation", value)}
        />
      </SettingContainer>
      <ToggleSwitch
        checked={keepVisible}
        onChange={(enabled) => updateSetting("overlay_keep_visible", enabled)}
        isUpdating={isUpdating("overlay_keep_visible")}
        label={t("dictationBox.keepVisible.title")}
        description={t("dictationBox.keepVisible.description")}
        descriptionMode="tooltip"
        grouped
      />
      <Slider
        value={linger}
        onChange={(value: number) =>
          updateSetting("overlay_linger_secs", Math.round(value))
        }
        min={5}
        max={60}
        step={5}
        label={t("dictationBox.linger.title")}
        description={t("dictationBox.linger.description")}
        descriptionMode="tooltip"
        grouped
        formatValue={(value) => `${Math.round(value)} s`}
        disabled={keepVisible}
      />
      <SettingContainer
        title={t("dictationBox.position.title")}
        description={t("dictationBox.position.description")}
        descriptionMode="tooltip"
        grouped
      >
        <div className="flex items-center gap-2">
          <span className="text-sm text-ink-2">
            {custom
              ? t("dictationBox.position.custom")
              : t("dictationBox.position.default")}
          </span>
          <Button
            variant="secondary"
            size="sm"
            disabled={!custom}
            onClick={async () => {
              await commands.resetOverlayPosition();
              await refreshSettings?.();
            }}
          >
            {t("dictationBox.position.reset")}
          </Button>
        </div>
      </SettingContainer>
    </>
  );
};
