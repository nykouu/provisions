import type { ReactNode, CSSProperties } from 'react';
export type IconName = 'back' | 'undo' | 'redo' | 'show' | 'hide' | 'image' | 'text' | 'plus' | 'search' | 'lock' | 'down' | 'check' | 'warn' | 'error' | 'play' | 'folder';
export type Anchor = 'top left' | 'top centre' | 'top right' | 'middle left' | 'centre' | 'middle right' | 'bottom left' | 'bottom centre' | 'bottom right';
export interface ButtonProps { kind?: 'tan' | 'primary' | 'plate' | 'danger' | 'link'; icon?: IconName; wide?: boolean; align?: 'left' | 'center'; disabled?: boolean; onClick?: () => void; children: ReactNode }
export interface IconButtonProps { icon: IconName; label: string; bare?: boolean; disabled?: boolean; onClick?: () => void }
export interface IconProps { name: IconName; size?: number; label?: string }
export interface TabsProps { items: string[]; value?: string; defaultValue?: string; label: string; onChange?: (item: string) => void }
export interface SegmentedProps { items: string[]; value?: string; defaultValue?: string; label: string; wide?: boolean; onChange?: (item: string) => void }
export interface PanelProps { title?: string; style?: CSSProperties; children: ReactNode }
export interface AdvancedProps { label?: string; open?: boolean; defaultOpen?: boolean; onToggle?: (open: boolean) => void; children: ReactNode }
export interface TextFieldProps { label: string; hint?: string; placeholder?: string; value?: string; defaultValue?: string; onChange?: (value: string) => void }
export interface SelectProps { label?: string; ariaLabel?: string; hint?: string; options: string[]; value?: string; defaultValue?: string; onChange?: (value: string) => void }
export interface CheckboxProps { label: string; checked?: boolean; defaultChecked?: boolean; onChange?: (checked: boolean) => void }
export interface SliderProps { label: string; unit?: string; min?: number; max?: number; step?: number; value?: number; defaultValue?: number; hint?: string; onChange?: (value: number) => void }
export interface AnchorPadProps { value?: Anchor; defaultValue?: Anchor; onChange?: (anchor: Anchor) => void }
export interface SwatchesProps { colors: { name: string; hex: string }[]; label?: string; value?: string; defaultValue?: string; onChange?: (hex: string) => void }
export interface ElementRowProps { name: string; note?: string; selected?: boolean; visible?: boolean; defaultVisible?: boolean; locked?: boolean; lockNote?: string; onSelect?: (event: { shiftKey: boolean }) => void; onVisible?: (visible: boolean) => void }
export interface ImageSlotProps { name: string; src?: string; tag?: string; selected?: boolean; add?: boolean; onClick?: () => void; children?: ReactNode }
export interface RatioPreviewProps { ratio: string; /** How tall the picture is, in pixels. */ tall?: number; selected?: boolean; problem?: string; note?: string; boxes?: [number, number, number, number][]; onClick?: () => void; children?: ReactNode }
export interface SelectionFrameProps { box: [number, number, number, number]; anchor?: Anchor; locked?: boolean; snapX?: number; snapY?: number }
export interface NoticeProps { kind?: 'warn' | 'error' | 'ok' | 'lock'; title: string; children?: ReactNode }

export function Button(props: ButtonProps): ReactNode;
export function IconButton(props: IconButtonProps): ReactNode;
export function Icon(props: IconProps): ReactNode;
export function Tabs(props: TabsProps): ReactNode;
export function Segmented(props: SegmentedProps): ReactNode;
export function Panel(props: PanelProps): ReactNode;
export function Advanced(props: AdvancedProps): ReactNode;
export function TextField(props: TextFieldProps): ReactNode;
export function Select(props: SelectProps): ReactNode;
export function Checkbox(props: CheckboxProps): ReactNode;
export function Slider(props: SliderProps): ReactNode;
export function AnchorPad(props: AnchorPadProps): ReactNode;
export function Swatches(props: SwatchesProps): ReactNode;
export function ElementRow(props: ElementRowProps): ReactNode;
export function ImageSlot(props: ImageSlotProps): ReactNode;
export function RatioPreview(props: RatioPreviewProps): ReactNode;
export function SelectionFrame(props: SelectionFrameProps): ReactNode;
export function Notice(props: NoticeProps): ReactNode;
