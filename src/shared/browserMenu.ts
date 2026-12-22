/**
 * 웹 페이지에서 나오는 오른쪽 클릭 메뉴(새로 고침, 인쇄 등)를 막는다.
 * 글을 쓰는 곳과 글자를 고른 곳에서는 복사와 붙여넣기를 할 수 있게 둔다.
 */
export function hideBrowserMenu(): void {
  window.addEventListener('contextmenu', (event) => {
    const editable = event.target instanceof Element && event.target.closest('input, textarea');
    if (!editable && window.getSelection()?.isCollapsed !== false) event.preventDefault();
  });
}
