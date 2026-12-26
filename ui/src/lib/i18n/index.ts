import type { Lang } from '../types';
import { en, type Dictionary } from './en';
import { tr } from './tr';

export const dictionaries: Record<Lang, Dictionary> = { en, tr };
