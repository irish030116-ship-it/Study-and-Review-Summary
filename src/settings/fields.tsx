import { useEffect, useId, useRef, useState, type ReactNode } from 'react';

const SAVE_DELAY_MS = 600;
const RANGE_SAVE_DELAY_MS = 200;

interface FieldProps {
  label: string;
  hint?: ReactNode;
}

interface TextFieldProps extends FieldProps {
  value: string;
  onCommit: (value: string) => Promise<void> | void;
  placeholder?: string;
  maxLength?: number;
  multiline?: boolean;
  /** 입력칸에 띄울 후보 */
  suggestions?: string[];
}

/** 입력을 멈추거나 칸을 벗어나면 저장한다. 고치는 동안에는 밖에서 바뀐 값이 끼어들지 않는다. */
export function TextField(props: TextFieldProps) {
  const { label, hint, value, onCommit, placeholder, maxLength, multiline, suggestions } = props;
  const id = useId();
  const [draft, setDraft] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  const save = async (next: string) => {
    clearTimeout(timer.current);
    if (next !== value) await onCommit(next);
  };
  const shared = {
    id,
    value: draft ?? value,
    placeholder,
    maxLength,
    onChange: (event: { target: { value: string } }) => {
      const next = event.target.value;
      setDraft(next);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => void save(next), SAVE_DELAY_MS);
    },
    onBlur: () => {
      if (draft === null) return;
      void save(draft).then(() => setDraft(null));
    },
  };
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      {multiline ? (
        <textarea rows={3} {...shared} />
      ) : (
        <input
          type="text"
          spellCheck={false}
          list={suggestions?.length ? `${id}-list` : undefined}
          {...shared}
        />
      )}
      {suggestions && suggestions.length > 0 && (
        <datalist id={`${id}-list`}>
          {suggestions.map((suggestion) => (
            <option key={suggestion} value={suggestion} />
          ))}
        </datalist>
      )}
      {hint && <p className="hint">{hint}</p>}
    </div>
  );
}

interface NumberFieldProps extends FieldProps {
  value: number | null;
  onCommit: (value: number | null) => Promise<void> | void;
  min: number;
  max: number;
  step?: number;
  placeholder?: string;
  /** 비워 둘 수 있으면 `true`. 비우면 `null`을 저장한다. */
  optional?: boolean;
}

export function NumberField({ value, onCommit, min, max, step, optional, ...rest }: NumberFieldProps) {
  const id = useId();
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    if (draft === null) return;
    const parsed = draft.trim() === '' ? null : Number(draft);
    const valid = parsed === null ? optional : Number.isFinite(parsed);
    const next = parsed === null ? null : Math.min(max, Math.max(min, parsed));
    void Promise.resolve(valid ? onCommit(next) : undefined).then(() => setDraft(null));
  };
  return (
    <div className="field">
      <label htmlFor={id}>{rest.label}</label>
      <input
        id={id}
        type="number"
        min={min}
        max={max}
        step={step}
        placeholder={rest.placeholder}
        value={draft ?? value ?? ''}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        onKeyDown={(event) => event.key === 'Enter' && commit()}
      />
      {rest.hint && <p className="hint">{rest.hint}</p>}
    </div>
  );
}

interface RangeFieldProps extends FieldProps {
  value: number;
  onCommit: (value: number) => Promise<void> | void;
  min: number;
  max: number;
  step: number;
  /** 화면에 보여 줄 모양. `1.2배`, `80%` */
  format: (value: number) => string;
}

/** 끄는 동안에는 숫자만 바꾸고, 멈추면 저장한다. */
export function RangeField({ label, hint, value, onCommit, min, max, step, format }: RangeFieldProps) {
  const id = useId();
  const [draft, setDraft] = useState<number | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const shown = draft ?? value;
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <div className="range">
        <input
          id={id}
          type="range"
          min={min}
          max={max}
          step={step}
          value={shown}
          onChange={(event) => {
            const next = Number(event.target.value);
            setDraft(next);
            clearTimeout(timer.current);
            timer.current = setTimeout(() => {
              void Promise.resolve(onCommit(next)).then(() => setDraft(null));
            }, RANGE_SAVE_DELAY_MS);
          }}
        />
        <output htmlFor={id}>{format(shown)}</output>
      </div>
      {hint && <p className="hint">{hint}</p>}
    </div>
  );
}

interface SelectFieldProps extends FieldProps {
  value: string;
  options: { value: string; label: string }[];
  onChange: (value: string) => void;
}

export function SelectField({ label, hint, value, options, onChange }: SelectFieldProps) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <select id={id} value={value} onChange={(event) => onChange(event.target.value)}>
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
      {hint && <p className="hint">{hint}</p>}
    </div>
  );
}

interface ToggleProps extends FieldProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}

export function Toggle({ label, hint, checked, onChange, disabled }: ToggleProps) {
  const id = useId();
  return (
    <div className="field field-toggle">
      <div>
        <label htmlFor={id}>{label}</label>
        {hint && <p className="hint">{hint}</p>}
      </div>
      <input
        id={id}
        type="checkbox"
        role="switch"
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.target.checked)}
      />
    </div>
  );
}

interface ChoiceProps<T extends string> extends FieldProps {
  value: T;
  options: { value: T; label: string; description?: string }[];
  onChange: (value: T) => void;
}

/** 선택지가 적을 때 쓰는 목록. 설명을 함께 보여 줄 수 있다. */
export function Choice<T extends string>({ label, hint, value, options, onChange }: ChoiceProps<T>) {
  const name = useId();
  return (
    <fieldset className="field choice">
      <legend>{label}</legend>
      <div className="choice-options">
        {options.map((option) => (
          <label key={option.value} className="choice-option">
            <input
              type="radio"
              name={name}
              value={option.value}
              checked={option.value === value}
              onChange={() => onChange(option.value)}
            />
            <span>
              <strong>{option.label}</strong>
              {option.description && <small>{option.description}</small>}
            </span>
          </label>
        ))}
      </div>
      {hint && <p className="hint">{hint}</p>}
    </fieldset>
  );
}

export function Section({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="section">
      {title && <h2>{title}</h2>}
      {children}
    </section>
  );
}
