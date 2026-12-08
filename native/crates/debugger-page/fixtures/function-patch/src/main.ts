import { Cart, discount } from './cart';
import { PedidoComponent } from './pedido.component';

(window as unknown as Record<string, unknown>).fixtures = { Cart, discount, PedidoComponent };
