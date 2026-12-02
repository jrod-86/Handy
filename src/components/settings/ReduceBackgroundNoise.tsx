import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

interface ReduceBackgroundNoiseProps {
  descriptionMode?: "tooltip" | "inline";
  grouped?: boolean;
}

export const ReduceBackgroundNoise: React.FC<ReduceBackgroundNoiseProps> = ({
  descriptionMode = "tooltip",
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const enabled = getSetting("reduce_background_noise") ?? false;

  return (
    <ToggleSwitch
      checked={enabled}
      onChange={(enabled) => updateSetting("reduce_background_noise", enabled)}
      isUpdating={isUpdating("reduce_background_noise")}
      label={t("settings.advanced.reduceBackgroundNoise.title")}
      description={t("settings.advanced.reduceBackgroundNoise.description")}
      descriptionMode={descriptionMode}
      grouped={grouped}
    />
  );
};
