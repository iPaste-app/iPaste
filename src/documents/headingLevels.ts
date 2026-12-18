export const headingLevels = [1, 2, 3, 4, 5] as const;
export const textStyles = [0, ...headingLevels] as const; // 0 = paragraph
export type TextStyle = (typeof textStyles)[number];
