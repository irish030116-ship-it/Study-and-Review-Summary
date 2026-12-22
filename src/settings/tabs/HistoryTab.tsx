import { useLayoutEffect, useRef } from 'react';
import type { StoredMessage } from '../../shared/generated/StoredMessage';
import { ConfirmButton } from '../ConfirmButton';
import { Section } from '../fields';
import type { TabProps } from '../SettingsApp';
import { useHistory } from '../useHistory';

export function HistoryTab({ settings }: TabProps) {
  const { history, error, loadOlder, clear } = useHistory();
  const messages = history?.messages ?? [];
  const list = useRef<HTMLDivElement>(null);
  const fromBottom = useRef(0);

  // 처음에는 가장 최근 대화가 보이고, 위에 이전 대화가 붙어도 읽던 곳이 움직이지 않게 한다.
  useLayoutEffect(() => {
    const element = list.current;
    if (element) element.scrollTop = element.scrollHeight - fromBottom.current;
  }, [history]);

  return (
    <Section>
      <p className="hint lead">
        이 PC에만 저장돼요. 대화할 때는 앞뒤가 이어지도록 가장 최근 대화만 모델에 함께 보내요.
      </p>
      {error && (
        <p className="problem" role="alert">
          {error.message} {error.hint}
        </p>
      )}
      {history && messages.length === 0 && <p className="hint">아직 나눈 대화가 없어요.</p>}
      {messages.length > 0 && (
        <>
          <div
            className="history"
            ref={list}
            role="log"
            aria-label="저장된 대화"
            tabIndex={0}
            onScroll={({ currentTarget }) => {
              fromBottom.current = currentTarget.scrollHeight - currentTarget.scrollTop;
            }}
          >
            {history?.hasOlder && (
              <button type="button" onClick={() => void loadOlder()}>
                이전 대화 더 보기
              </button>
            )}
            {groupByDay(messages).map(([day, items]) => (
              <section key={day}>
                <h3>{day}</h3>
                {items.map((message) => (
                  <Message key={message.id} message={message} name={settings.character.name} />
                ))}
              </section>
            ))}
          </div>
          <ConfirmButton
            label="모두 지우기"
            question="대화 기록을 모두 지울까요? 되돌릴 수 없어요. 기억은 남아 있어요."
            confirmLabel="모두 지우기"
            onConfirm={() => void clear()}
          />
        </>
      )}
    </Section>
  );
}

function Message({ message, name }: { message: StoredMessage; name: string }) {
  const time = new Date(message.createdAt).toLocaleTimeString('ko-KR', {
    hour: 'numeric',
    minute: '2-digit',
  });
  return (
    <div className="message" data-role={message.role}>
      <small>
        {message.role === 'user' ? '나' : name} · {time}
        {message.origin === 'proactive' && ' · 먼저 건넨 말'}
      </small>
      <p>{message.content}</p>
    </div>
  );
}

function groupByDay(messages: StoredMessage[]): [day: string, items: StoredMessage[]][] {
  const describe = ({ createdAt }: StoredMessage) =>
    new Date(createdAt).toLocaleDateString('ko-KR', {
      year: 'numeric',
      month: 'long',
      day: 'numeric',
      weekday: 'short',
    });
  return [...Map.groupBy(messages, describe)];
}
