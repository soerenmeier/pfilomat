import type { Request } from 'chuchi';
import type { Route, Router } from '.';

export default class LoadProps {
	router: Router;
	route: Route | null;
	req: Request;
	redirect: string | null;

	constructor(obj: { router: Router; route: Route | null; req: Request }) {
		this.router = obj.router;
		this.route = obj.route;
		this.req = obj.req;
		this.redirect = null;
	}

	setRedirect(url: string) {
		this.redirect = url;
	}
}

export type LoadPropsFn<
	P extends Record<string, any> = object,
	R extends Record<string, any> = object,
> = (props: P, lp: LoadProps) => Promise<R | null | void> | void;
