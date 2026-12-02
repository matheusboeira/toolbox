import { describe, expect, it } from 'vitest';
import { folderName, projectPath } from './project-folder.ts';

describe('projectPath', () => {
  it('reads the path Vite serves a file at', () => {
    expect(projectPath('http://localhost:9090/src/pages/sign-in.form.tsx?t=1712')).toBe('src/pages/sign-in.form.tsx');
    expect(projectPath('http://localhost:9090/src/my%20page.tsx')).toBe('src/my page.tsx');
  });

  it('drops the webpack prefix', () => {
    expect(projectPath('webpack:///./src/app/app.component.ts')).toBe('src/app/app.component.ts');
    expect(projectPath('webpack://shop/src/app/cart.service.ts')).toBe('src/app/cart.service.ts');
  });

  it('finds no path for a bare origin', () => {
    expect(projectPath('http://localhost:4200/')).toBeUndefined();
  });
});

describe('folderName', () => {
  it('keeps the last folder', () => {
    expect(folderName('C:\\Users\\ana\\Projects\\shop\\')).toBe('shop');
  });
});
