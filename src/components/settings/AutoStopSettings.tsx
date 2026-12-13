import React from "react";
import { useTranslation } from "react-i18next";
import { useSettings } from "@/hooks/useSettings";
import { Slider } from "../ui/Slider";
import { ToggleSwitch } from "../ui/ToggleSwitch";

/** Fork: stop dictation by itself after a stretch with no speech. */
export const AutoStopSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const enabled = getSetting("auto_stop_enabled") ?? true;
  const seconds = getSetting("auto_stop_silence_secs") ?? 20;

  return (
    <>
      <ToggleSwitch
        checked={enabled}
        onChange={(value) => updateSetting("auto_stop_enabled", value)}
        isUpdating={isUpdating("auto_stop_enabled")}
        label={t("autoStop.toggle.title")}
        description={t("autoStop.toggle.description")}
        descriptionMode="tooltip"
        grouped
      />
      <Slider
        value={seconds}
        onChange={(value: number) =>
          updateSetting("auto_stop_silence_secs", Math.round(value))
        }
        min={5}
        max={120}
        step={5}
        label={t("autoStop.seconds.title")}
        description={t("autoStop.seconds.description")}
        descriptionMode="tooltip"
        grouped
        formatValue={(value) => `${Math.round(value)} s`}
        disabled={!enabled}
      />
    </>
  );
};
