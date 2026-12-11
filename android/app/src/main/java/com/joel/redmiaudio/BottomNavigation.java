package com.joel.redmiaudio;

import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.RippleDrawable;
import android.view.Gravity;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.function.IntConsumer;

/** The same three destinations can use a floating bar or a solid dock. */
final class BottomNavigation extends LinearLayout {
    private static final String[] LABELS = {"Audio", "Conectar", "Ajustes"};
    private static final int[] ICONS = {R.drawable.nav_audio, R.drawable.nav_connect, R.drawable.nav_settings};
    private final AppStyle style;
    private final boolean bubble;
    private final LinearLayout[] tabs = new LinearLayout[LABELS.length];
    private final FrameLayout[] iconSlots = new FrameLayout[LABELS.length];
    private final ImageView[] icons = new ImageView[LABELS.length];
    private final TextView[] labels = new TextView[LABELS.length];

    BottomNavigation(AppStyle style, boolean bubble, IntConsumer navigate) {
        super(style.activity);
        this.style = style;
        this.bubble = bubble;
        setOrientation(HORIZONTAL);
        setBaselineAligned(false);
        setPadding(dp(bubble ? 5 : 0), dp(bubble ? 5 : 0), dp(bubble ? 5 : 0), dp(bubble ? 5 : 0));
        setBackground(style.shape(style.surface, bubble ? 28 : 0));
        for (int i = 0; i < LABELS.length; i++) {
            final int destination = i;
            LinearLayout tab = new LinearLayout(style.activity) {
                @Override public void onInitializeAccessibilityNodeInfo(AccessibilityNodeInfo info) {
                    super.onInitializeAccessibilityNodeInfo(info);
                    info.setClassName("android.widget.Button");
                    info.setSelected(isSelected());
                }
            };
            tab.setOrientation(VERTICAL);
            tab.setGravity(Gravity.CENTER);
            tab.setFocusable(true);
            tab.setContentDescription(LABELS[i]);
            tab.setOnClickListener(view -> navigate.accept(destination));
            addView(tab, new LayoutParams(0, -1, 1));
            tabs[i] = tab;

            FrameLayout slot = new FrameLayout(style.activity);
            slot.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            tab.addView(slot, new LayoutParams(dp(52), dp(30)));
            iconSlots[i] = slot;
            ImageView icon = new ImageView(style.activity);
            icon.setImageResource(ICONS[i]);
            icon.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            slot.addView(icon, new FrameLayout.LayoutParams(dp(21), dp(21), Gravity.CENTER));
            icons[i] = icon;

            TextView label = style.label(LABELS[i], 12, false);
            label.setGravity(Gravity.CENTER);
            label.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            tab.addView(label, new LayoutParams(-1, -2));
            labels[i] = label;
        }
    }

    void select(int active) {
        for (int i = 0; i < tabs.length; i++) {
            boolean selected = i == active;
            boolean wasSelected = tabs[i].isSelected();
            tabs[i].setSelected(selected);
            int fill = !bubble && selected ? style.container : android.graphics.Color.TRANSPARENT;
            int radius = bubble ? 22 : 0;
            tabs[i].setBackground(new RippleDrawable(ColorStateList.valueOf(style.dark ? 0x33ffffff : 0x22000000),
                    style.shape(fill, radius), style.shape(0xffffffff, radius)));
            iconSlots[i].setBackground(bubble && selected ? style.shape(style.container, 16) : null);
            icons[i].setColorFilter(selected ? style.onContainer : style.muted);
            labels[i].setTextColor(selected ? (bubble ? style.primary : style.onContainer) : style.muted);
            labels[i].setTypeface(Typeface.create(selected ? "sans-serif-medium" : "sans-serif", Typeface.NORMAL));
            if (selected && !wasSelected && isLaidOut()) {
                iconSlots[i].setScaleX(.85f);
                iconSlots[i].animate().scaleX(1f).setDuration(150).start();
            }
        }
    }

    private int dp(int value) { return style.dp(value); }
}
