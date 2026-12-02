import React from "react";
import { useTranslation } from "react-i18next";
import { SettingContainer } from "../ui/SettingContainer";
import { useSettings } from "@/hooks/useSettings";
import {
  ACCENT_PRESETS,
  DEFAULT_ACCENT,
  applyAccent,
  isHexColor,
} from "@/lib/utils/theme";

interface AccentColorSelectorProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

export const AccentColorSelector: React.FC<AccentColorSelectorProps> =
  React.memo(({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { settings, updateSetting } = useSettings();
    const current = settings?.accent_color ?? null;

    const choose = (color: string | null) => {
      applyAccent(color);
      updateSetting("accent_color", color);
    };

    const isCustom =
      isHexColor(current) && !ACCENT_PRESETS.some((p) => p.color === current);

    return (
      <SettingContainer
        title={t("accentColor.title")}
        description={t("accentColor.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      >
        <div className="flex items-center gap-1.5">
          {ACCENT_PRESETS.map((preset) => {
            const selected = preset.color === current;
            return (
              <button
                key={preset.id}
                type="button"
                title={t(`accentColor.presets.${preset.id}`)}
                aria-label={t(`accentColor.presets.${preset.id}`)}
                aria-pressed={selected}
                onClick={() => choose(preset.color)}
                className={`h-6 w-6 rounded-full border-2 transition-transform hover:scale-110 ${
                  selected ? "border-text" : "border-transparent"
                }`}
                style={{ backgroundColor: preset.color ?? DEFAULT_ACCENT }}
              />
            );
          })}
          <label
            title={t("accentColor.custom")}
            className={`relative h-6 w-6 cursor-pointer overflow-hidden rounded-full border-2 ${
              isCustom ? "border-text" : "border-transparent"
            }`}
            style={{
              background: isCustom
                ? (current as string)
                : "conic-gradient(#f87171, #fb923c, #4ade80, #2dd4bf, #60a5fa, #a78bfa, #f87171)",
            }}
          >
            <input
              type="color"
              aria-label={t("accentColor.custom")}
              className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
              value={isHexColor(current) ? current : DEFAULT_ACCENT}
              onChange={(e) => choose(e.target.value)}
            />
          </label>
        </div>
      </SettingContainer>
    );
  });

AccentColorSelector.displayName = "AccentColorSelector";
