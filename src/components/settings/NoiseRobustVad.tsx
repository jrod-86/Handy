import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

interface NoiseRobustVadProps {
  descriptionMode?: "tooltip" | "inline";
  grouped?: boolean;
}

export const NoiseRobustVad: React.FC<NoiseRobustVadProps> = ({
  descriptionMode = "tooltip",
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const enabled = getSetting("noise_robust_vad") ?? true;
  const vadEnabled = getSetting("vad_enabled") ?? true;

  return (
    <ToggleSwitch
      checked={enabled}
      onChange={(enabled) => updateSetting("noise_robust_vad", enabled)}
      isUpdating={isUpdating("noise_robust_vad")}
      disabled={!vadEnabled}
      label={t("settings.advanced.noiseRobustVad.title")}
      description={t("settings.advanced.noiseRobustVad.description")}
      descriptionMode={descriptionMode}
      grouped={grouped}
    />
  );
};
